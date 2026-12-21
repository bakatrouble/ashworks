// SPDX-License-Identifier: LGPL-3.0-or-later
//! Part translation into output of `printGraph` (split of
//! `Graph.java`): translate with exception-restart handling
//! and trailing script-end append.
//!
//! Step-7 flip: instruction translation still appends
//! legacy items (the `GraphSource` sink is unchanged this
//! step), so the part runs with a fresh legacy connected
//! list on the stack; at part end the connected items and
//! the direct output items convert to statements in
//! legacy order (connected first, then direct) and append
//! to the output cell. The legacy preceding-output
//! fallback is no longer fed from here (see design doc
//! seam notes; dual-runs judge).

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::print_state::{PrintCx, is_exit_stmt};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::{StmtList, sl_extend_plain, sl_last, sl_len, sl_snapshot};

impl Graph {
    /// Translates the part into `output`; returns a restart
    /// part on exception-at-part-start, else None.
    #[expect(clippy::too_many_arguments, reason = "Java printGraph locals")]
    pub(crate) fn translate_into_output(
        &mut self,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        current_ret: &StmtList,
        output: &StmtList,
        code: &Rc<dyn GraphSource>,
        linear_output_start: usize,
    ) -> Option<GraphPartRef> {
        let _ = linear_output_start;
        let code_ref = code.clone();
        let mut ip_start = part.borrow().start;
        let mut ex_happened;
        let mut restart_at_part: Option<GraphPartRef> = None;
        loop {
            ex_happened = false;
            // Fresh legacy connected list for the duration
            // of instruction translation (handlers append
            // legacy items and pop with the legacy
            // fallbacks); converted to statements below.
            let mut out_vec: Vec<crate::graph::item_arena::ItemId> = Vec::new();
            stack.set_connected_output(
                sl_len(current_ret),
                Vec::new(),
                Some(cx.local_data.clone()),
            );
            let translate_result = code_ref.translate_part(
                &mut out_vec,
                self,
                part,
                cx.local_data,
                stack,
                ip_start,
                part.borrow().end,
                cx.static_operation,
                cx.path,
            );
            let connected_boxes: Vec<Box<dyn GraphTargetItem>> = stack
                .take_connected_output()
                .unwrap_or_default()
                .into_iter()
                .map(crate::ir::node::Node::into_legacy)
                .collect();
            if stack.empty_pop_count > 0 {
                cx.has_empty_stack_pops.set_val(true);
            }
            // Legacy order: connected items first, then the
            // direct output items (the old restore put the
            // pending connected stream before the cell).
            let ld = cx.ir_ld();
            let dialect = cx.dialect();
            let mut all_ids = crate::graph::item_arena::ids_from_boxes(connected_boxes);
            all_ids.extend(out_vec);
            let stmts = stack.convert_queue_ir(&all_ids, &ld, dialect);
            sl_extend_plain(output, stmts);
            match translate_result {
                Ok(()) => break,
                Err(ex) => {
                    for candidate in cx.all_parts {
                        let (c_start, c_end) = {
                            let borrowed = candidate.borrow();
                            (borrowed.start, borrowed.end)
                        };
                        if ex.get_ip() >= c_start && ex.get_ip() <= c_end {
                            if ex.get_ip() == c_start {
                                let output_items = sl_snapshot(output);
                                sl_extend_plain(current_ret, output_items);
                                restart_at_part = Some(candidate.clone());
                            } else {
                                ex_happened = true;
                                ip_start = ex.get_ip();
                            }
                            break;
                        }
                    }
                    if restart_at_part.is_some() {
                        break;
                    }
                    if !ex_happened {
                        break;
                    }
                }
            }
        }
        if let Some(restart) = restart_at_part.clone() {
            return Some(restart.clone());
        }
        if code_ref.size().saturating_sub(1) <= part.borrow().end
            && self
                .get_next_parts(&*cx.local_data.borrow(), part)
                .is_empty()
        {
            let last_is_exit = sl_last(output).is_some_and(|last| is_exit_stmt(&last));
            if !last_is_exit {
                // Legacy sequence: checkout, exit-item
                // append (finish-drains stack leftovers
                // ahead of the script end), restore.
                let ld = cx.ir_ld();
                let dialect = cx.dialect();
                self.stack_set_connected_stmt(stack, output, sl_len(current_ret));
                let drained = stack.script_end_drain_stmts(&ld, dialect, self.dialect.clone());
                sl_extend_plain(output, drained);
                self.stack_restore_connected_stmt(stack, output);
            }
        }
        None
    }
}

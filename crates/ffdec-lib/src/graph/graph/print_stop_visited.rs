// SPDX-License-Identifier: LGPL-3.0-or-later
//! Stop-part and visited-part handling of `printGraph`
//! (split of `Graph.java`; step-7 flip onto `StmtList`).

use std::rc::Rc;

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::{PrintCx, PrintState, is_exit_stmt};
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::item_arena::SourceId;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::Stmt;
use crate::ir::print_arena::sl_extend_plain;
use crate::ir::print_arena::{StmtList, sl_last, sl_len, sl_push};

impl GraphContext {
    /// Stop/visited section; returns true when the main
    /// loop must end.
    #[expect(clippy::too_many_arguments, reason = "Java printGraph locals")]
    pub(crate) fn check_stop_and_visited(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        ret_local: &StmtList,
        part: &GraphPartRef,
        code: &Rc<dyn GraphSource>,
        local_line_start: Option<&SourceId>,
        stack: &mut TranslateStack,
    ) -> bool {
        if contains_part(stop_part, part) {
            let mut is_real_stop_part = false;
            for idx in (0..stop_part_kind.len()).rev() {
                if stop_part_kind[idx] == StopPartKind::Other
                    && stop_part
                        .get(idx)
                        .is_some_and(|candidate| Rc::ptr_eq(candidate, part))
                {
                    is_real_stop_part = true;
                    break;
                }
                if stop_part_kind[idx] == StopPartKind::BlockClose {
                    if stop_part
                        .get(idx)
                        .is_some_and(|candidate| Rc::ptr_eq(candidate, part))
                    {
                        is_real_stop_part = true;
                    }
                    break;
                }
            }
            if is_real_stop_part {
                if let Some(current) = &state.current_loop {
                    current.borrow_mut().phase = 0;
                }
                return true;
            }
        }

        if code.size() <= part.borrow().start {
            let last_is_exit = sl_last(ret_local).is_some_and(|last| is_exit_stmt(&last));
            if !last_is_exit {
                // Legacy sequence: checkout, exit-item
                // append (finish-drains stack leftovers
                // ahead of the script end), restore.
                let ld = cx.ir_ld();
                let dialect = cx.dialect();
                self.stack_set_connected_stmt(stack, ret_local, 0);
                let drained = stack.script_end_drain_stmts(&ld, dialect, self.dialect.clone());
                sl_extend_plain(ret_local, drained);
                self.stack_restore_connected_stmt(stack, ret_local);
            }
            return true;
        }

        let v_can_handle_visited = {
            let local_borrow = cx.local_data.borrow();
            self.can_handle_visited(&*local_borrow, part)
        };
        if v_can_handle_visited {
            if contains_part(cx.visited, part) {
                // Goto to an already-visited part: ensure a label.
                let label_name = self.ensure_part_label(cx, part, local_line_start.copied());
                sl_push(
                    ret_local,
                    Stmt::Goto {
                        label: label_name.map(Rc::from),
                        body: None,
                    },
                );
                self.goto_target_ips.insert(part.borrow().start);
                cx.local_data.borrow().gotos_used().set_val(true);
                return true;
            }
            cx.visited.push(part.clone());
            cx.part_codes.push((part.clone(), ret_local.clone()));
            let pos = i32::try_from(sl_len(ret_local)).unwrap_or(i32::MAX);
            cx.part_code_pos.push((part.clone(), pos));
        }
        false
    }
}

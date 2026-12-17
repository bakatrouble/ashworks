// SPDX-License-Identifier: LGPL-3.0-or-later
//! Part translation into output of `printGraph` (split of
//! `Graph.java`): translate with exception-restart handling
//! and trailing script-end append.

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_extend_plain, cmd_len};
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Translates the part into `output`; returns a restart
    /// part on exception-at-part-start, else None.
    #[allow(clippy::too_many_arguments, reason = "Java printGraph locals")]
    pub(crate) fn translate_into_output(
        &mut self,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        current_ret: &CmdList,
        output: &CmdList,
        code: &Rc<dyn GraphSource>,
        linear_output_start: usize,
    ) -> Option<GraphPartRef> {
        let code_ref = code.clone();
        let mut ip_start = part.borrow().start;
        let mut ex_happened;
        let mut restart_at_part: Option<GraphPartRef> = None;
        loop {
            ex_happened = false;
            // Output cell is checked out into the stack;
            // translate into a plain vec then restore.
            let mut out_vec: Vec<Box<dyn GraphTargetItem>> = Vec::new();
            self.stack_set_connected(stack, output, cx.local_data, cmd_len(current_ret));
            {
                let preceding_snapshot: Vec<Box<dyn GraphTargetItem>> = current_ret
                    .borrow()
                    .items()
                    .iter()
                    .map(|item| item.clone_box())
                    .collect();
                stack.set_preceding_output(preceding_snapshot, linear_output_start);
            }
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
            stack.clear_preceding_output();
            cmd_extend_plain(output, out_vec);
            if stack.empty_pop_count > 0 {
                cx.has_empty_stack_pops.set_val(true);
            }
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
                                let output_items =
                                    crate::graph::graph::cmd_list::cmd_snapshot(output);
                                cmd_extend_plain(current_ret, output_items);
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
        self.stack_restore_connected(stack, output);
        if code_ref.size().saturating_sub(1) <= part.borrow().end
            && self
                .get_next_parts(&*cx.local_data.borrow(), part)
                .is_empty()
        {
            let last_is_exit = output.borrow().items().last().is_some_and(|last| {
                last.as_any().downcast_ref::<ScriptEndItem>().is_some()
                    || is_exit_item(last.as_ref())
            });
            if !last_is_exit {
                self.stack_set_connected(stack, output, cx.local_data, cmd_len(current_ret));
                stack.add_to_output(Box::new(ScriptEndItem::new(self.dialect.clone())));
                self.stack_restore_connected(stack, output);
            }
        }
        None
    }
}

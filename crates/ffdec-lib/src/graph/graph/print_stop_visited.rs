// SPDX-License-Identifier: LGPL-3.0-or-later
//! Stop-part and visited-part handling of `printGraph`
//! (split of `Graph.java`).

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_last, cmd_len, cmd_push};
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Stop/visited section; returns true when the main
    /// loop must end.
    #[allow(clippy::too_many_arguments, reason = "Java printGraph locals")]
    pub(crate) fn check_stop_and_visited(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        ret_local: &CmdList,
        part: &GraphPartRef,
        code: &Rc<dyn GraphSource>,
        local_line_start: Option<&Rc<dyn GraphSourceItem>>,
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
            let last_is_exit = cmd_last(ret_local).is_some_and(|last| {
                last.as_any().downcast_ref::<ScriptEndItem>().is_some()
                    || is_exit_item(last.as_ref())
            });
            if !last_is_exit {
                self.stack_set_connected(stack, ret_local, cx.local_data, 0);
                stack.add_to_output(Box::new(ScriptEndItem::new(self.dialect.clone())));
                self.stack_restore_connected(stack, ret_local);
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
                let label_name = self.ensure_part_label(cx, part, local_line_start);
                cmd_push(
                    ret_local,
                    Box::new(GotoItem::new(
                        self.dialect.clone(),
                        None,
                        local_line_start.cloned(),
                        label_name,
                    )),
                );
                self.goto_target_ips.insert(part.borrow().start);
                cx.local_data.borrow().gotos_used().set_val(true);
                return true;
            }
            cx.visited.push(part.clone());
            cx.part_codes.push((part.clone(), ret_local.clone()));
            let pos = i32::try_from(cmd_len(ret_local)).unwrap_or(i32::MAX);
            cx.part_code_pos.push((part.clone(), pos));
        }
        false
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop boundary handling of `printGraph` (split of
//! `Graph.java`): loop entry detection and break/continue
//! emission at loop boundaries.

use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::{CmdList, cmd_push};
use crate::graph::graph::print_stack_ref::opt_ptr_eq;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_source_item::GraphSourceItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::translate_stack::TranslateStack;

impl Graph {
    /// Loop-entry/boundary section; returns true when a
    /// break/continue was emitted (main loop ends).
    #[allow(clippy::too_many_arguments, reason = "Java printGraph locals")]
    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java printGraph loop-boundary section kept whole"
    )]
    pub(crate) fn check_loop_boundaries(
        &mut self,
        cx: &mut PrintCx<'_>,
        state: &mut PrintState,
        stack: &mut TranslateStack,
        ret_local: &CmdList,
        part: &GraphPartRef,
        code: &Rc<dyn GraphSource>,
        local_line_start: Option<&Rc<dyn GraphSourceItem>>,
    ) -> bool {
        let v_can_handle_loop = {
            let local_borrow = cx.local_data.borrow();
            self.can_handle_loop(&*local_borrow, part, cx.loops.as_slice(), &*cx.throw_states)
        };
        let mut ignored_loop: Option<LoopRef> = None;
        for el in cx.loops.iter() {
            let (is_continue, phase) = {
                let borrowed = el.borrow();
                (
                    opt_ptr_eq(borrowed.loop_continue.as_ref(), part),
                    borrowed.phase,
                )
            };
            if is_continue && phase == 0 {
                if v_can_handle_loop {
                    el.borrow_mut().phase = 1;
                    state.current_loop = Some(el.clone());
                    state.is_loop = true;
                } else {
                    ignored_loop = Some(el.clone());
                }
                break;
            }
        }
        if state.is_loop {
            self.make_all_commands_cmd(ret_local, stack);
        }

        let mut broke_out = false;
        for l in (0..cx.loops.len()).rev() {
            let el = cx.loops[l].clone();
            if ignored_loop
                .as_ref()
                .is_some_and(|ignored| Rc::ptr_eq(ignored, &el))
            {
                continue;
            }
            if state
                .current_loop
                .as_ref()
                .is_some_and(|current| Rc::ptr_eq(current, &el))
            {
                continue;
            }
            let (phase, id, loop_break, loop_pre_continue) = {
                let borrowed = el.borrow();
                (
                    borrowed.phase,
                    borrowed.id,
                    borrowed.loop_break.clone(),
                    borrowed.loop_pre_continue.clone(),
                )
            };
            if phase == 4 {
                el.borrow_mut().phase = 1;
                continue;
            }
            if phase != 1 {
                continue;
            }
            if self.is_loop_break_target(loop_break.as_ref(), part) {
                if let Some(current) = &state.current_loop {
                    current.borrow_mut().phase = 0;
                }
                self.make_all_commands_cmd(ret_local, stack);
                let mut br_item =
                    BreakItem::new(self.dialect.clone(), None, local_line_start.cloned(), id);
                if part.borrow().start >= code.size() - 1 {
                    br_item.is_script_end = true;
                }
                cmd_push(ret_local, Box::new(br_item));
                broke_out = true;
                break;
            }
            if opt_ptr_eq(loop_pre_continue.as_ref(), part) {
                if let Some(current) = &state.current_loop {
                    current.borrow_mut().phase = 0;
                }
                self.make_all_commands_cmd(ret_local, stack);
                cmd_push(
                    ret_local,
                    Box::new(ContinueItem::new(
                        self.dialect.clone(),
                        None,
                        local_line_start.cloned(),
                        id,
                    )),
                );
                broke_out = true;
                break;
            }
            let loop_continue = el.borrow().loop_continue.clone();
            if opt_ptr_eq(loop_continue.as_ref(), part) {
                if let Some(current) = &state.current_loop {
                    current.borrow_mut().phase = 0;
                }
                self.make_all_commands_cmd(ret_local, stack);
                cmd_push(
                    ret_local,
                    Box::new(ContinueItem::new(
                        self.dialect.clone(),
                        None,
                        local_line_start.cloned(),
                        id,
                    )),
                );
                broke_out = true;
                break;
            }
        }
        broke_out
    }
}

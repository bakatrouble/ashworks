// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop boundary handling of `printGraph` (split of
//! `Graph.java`): loop entry detection and break/continue
//! emission at loop boundaries.

use std::rc::Rc;

use super::print_stop_visited::{CheckStopAndVisitedInputs, check_stop_and_visited};
use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::hooks::graph_hooks_base::BaseCheckPartWithOutputInputs;
use crate::graph::hooks::graph_hooks_base::is_loop_break_target;
use crate::graph::hooks::hooks_dispatch::check_part_with_output;
use crate::graph::hooks::loop_hooks::can_handle_loop;
use crate::graph::ir::Stmt;
use crate::graph::ir::print_arena::{StmtList, empty_stmt_list, sl_push};
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_stack_ref::opt_ptr_eq;
use crate::graph::print::print_state::{PrintCx, PrintState};
use crate::graph::print::print_stmt_connected::make_all_commands_cmd;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

/// Arguments for [`check_loop_boundaries`].
pub(crate) struct CheckLoopBoundariesInputs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub state: &'a mut PrintState,
    pub stack: &'a mut TranslateStack,
    pub ret_local: &'a StmtList,
    pub part: &'a GraphPartRef,
    pub code: &'a Rc<dyn GraphSource>,
    pub local_line_start: Option<&'a SourceId>,
}

pub(crate) fn check_loop_boundaries(args: CheckLoopBoundariesInputs) -> bool {
    let mut args = args;
    let _ = args.local_line_start;
    let v_can_handle_loop = {
        let local_borrow = args.cx.inputs.local_data.borrow();
        can_handle_loop(
            args.graph,
            &*local_borrow,
            args.part,
            args.cx.output.loops.as_slice(),
            &*args.cx.inputs.throw_states,
        )
    };
    let ignored_loop = scan_ignored_loop(&mut args, v_can_handle_loop);
    if args.state.is_loop {
        make_all_commands_cmd(args.graph, args.cx, args.ret_local, args.stack);
    }
    check_loop_break_targets(&mut args, ignored_loop.as_ref())
}

/// Ignored-loop scan of [`check_loop_boundaries`].
fn scan_ignored_loop(
    args: &mut CheckLoopBoundariesInputs,
    v_can_handle_loop: bool,
) -> Option<LoopRef> {
    let mut ignored_loop: Option<LoopRef> = None;
    for el in args.cx.output.loops.iter() {
        let (is_continue, phase) = {
            let borrowed = el.borrow();
            (
                opt_ptr_eq(borrowed.loop_continue.as_ref(), args.part),
                borrowed.phase,
            )
        };
        if is_continue && phase == 0 {
            if v_can_handle_loop {
                el.borrow_mut().phase = 1;
                args.state.current_loop = Some(el.clone());
                args.state.is_loop = true;
            } else {
                ignored_loop = Some(el.clone());
            }
            break;
        }
    }
    ignored_loop
}

/// Break-target sweep of [`check_loop_boundaries`];
/// true when a break/continue was emitted.
fn check_loop_break_targets(
    args: &mut CheckLoopBoundariesInputs,
    ignored_loop: Option<&LoopRef>,
) -> bool {
    for l in (0..args.cx.output.loops.len()).rev() {
        let el = args.cx.output.loops[l].clone();
        if ignored_loop.is_some_and(|ignored| Rc::ptr_eq(ignored, &el)) {
            continue;
        }
        if args
            .state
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
        if is_loop_break_target(args.graph, loop_break.as_ref(), args.part) {
            if let Some(current) = &args.state.current_loop {
                current.borrow_mut().phase = 0;
            }
            make_all_commands_cmd(args.graph, args.cx, args.ret_local, args.stack);
            let script_end_return = args.part.borrow().start >= args.code.size() - 1;
            sl_push(
                args.ret_local,
                Stmt::Break {
                    label: None,
                    script_end_return,
                    loop_id: id,
                },
            );
            return true;
        }
        if opt_ptr_eq(loop_pre_continue.as_ref(), args.part) {
            if let Some(current) = &args.state.current_loop {
                current.borrow_mut().phase = 0;
            }
            make_all_commands_cmd(args.graph, args.cx, args.ret_local, args.stack);
            sl_push(
                args.ret_local,
                Stmt::Continue {
                    label: None,
                    loop_id: id,
                },
            );
            return true;
        }
        let loop_continue = el.borrow().loop_continue.clone();
        if opt_ptr_eq(loop_continue.as_ref(), args.part) {
            if let Some(current) = &args.state.current_loop {
                current.borrow_mut().phase = 0;
            }
            make_all_commands_cmd(args.graph, args.cx, args.ret_local, args.stack);
            sl_push(
                args.ret_local,
                Stmt::Continue {
                    label: None,
                    loop_id: id,
                },
            );
            return true;
        }
    }
    false
}

/// Read-only inputs of [`entry_checks`].
pub(crate) struct EntryChecksInputs<'a> {
    pub ret_local: &'a StmtList,
    pub parent: Option<&'a GraphPartRef>,
    pub part_in_loop: &'a Option<GraphPartRef>,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub code: &'a Rc<dyn GraphSource>,
}

/// Outcome of [`entry_checks`].
pub(crate) enum EntryOutcome {
    Break,
    Proceed {
        part: GraphPartRef,
        local_line_start: Option<SourceId>,
    },
}

/// Entry checks of one `printGraph` iteration:
/// part-output check, loop boundaries, stop and
/// visited checks.
pub(crate) fn entry_checks(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    inputs: &EntryChecksInputs<'_>,
) -> EntryOutcome {
    let ret_local = inputs.ret_local;
    let parent = inputs.parent;
    let part_in_loop = inputs.part_in_loop;
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let code = inputs.code;
    let Some(current_part) = part_in_loop.clone() else {
        return EntryOutcome::Break;
    };
    let local_data_ref = cx.inputs.local_data;
    let all_parts_ref = cx.inputs.all_parts;
    let Some(checked) = check_part_with_output(
        graph,
        cx,
        stack,
        &BaseCheckPartWithOutputInputs {
            output: ret_local,
            local_data: local_data_ref,
            prev: parent,
            part: &current_part,
            all_parts: all_parts_ref,
        },
    ) else {
        return EntryOutcome::Break;
    };
    let part = checked;
    state.precontinue_commands = empty_stmt_list();
    let local_line_start = cx.inputs.local_data.borrow().line_start_instruction();
    if check_loop_boundaries(CheckLoopBoundariesInputs {
        graph,
        cx,
        state,
        stack,
        ret_local,
        part: &part,
        code,
        local_line_start: local_line_start.as_ref(),
    }) {
        return EntryOutcome::Break;
    }
    if check_stop_and_visited(
        graph,
        cx,
        state,
        stack,
        &CheckStopAndVisitedInputs {
            stop_part,
            stop_part_kind,
            ret_local,
            part: &part,
            code,
            local_line_start: local_line_start.as_ref(),
        },
    ) {
        return EntryOutcome::Break;
    }
    EntryOutcome::Proceed {
        part,
        local_line_start,
    }
}

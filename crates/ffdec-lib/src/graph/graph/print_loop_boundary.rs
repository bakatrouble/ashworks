// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop boundary handling of `printGraph` (split of
//! `Graph.java`): loop entry detection and break/continue
//! emission at loop boundaries.

use std::rc::Rc;

use super::hooks::can_handle_loop;
use super::hooks_dispatch::{CheckPartWithOutputArgs, check_part_with_output};
use super::print_helpers::is_loop_break_target;
use super::print_stmt_connected::make_all_commands_cmd;
use super::print_stop_visited::{CheckStopAndVisitedArgs, check_stop_and_visited};
use crate::graph::graph::GraphContext;
use crate::graph::graph::print_stack_ref::opt_ptr_eq;
use crate::graph::graph::print_state::{PrintCx, PrintState};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::item_arena::SourceId;
use crate::graph::loop_::LoopRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::Stmt;
use crate::ir::print_arena::{StmtList, sl_push, stmt_list_new};

/// Arguments for [`check_loop_boundaries`].
pub(crate) struct CheckLoopBoundariesArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub state: &'a4 mut PrintState,
    pub stack: &'a5 mut TranslateStack,
    pub ret_local: &'a6 StmtList,
    pub part: &'a7 GraphPartRef,
    pub code: &'a8 Rc<dyn GraphSource>,
    pub local_line_start: Option<&'a9 SourceId>,
}

pub(crate) fn check_loop_boundaries(
    args: CheckLoopBoundariesArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> bool {
    let mut args = args;
    let _ = args.local_line_start;
    let v_can_handle_loop = {
        let local_borrow = args.cx.local_data.borrow();
        can_handle_loop(
            args.graph,
            &*local_borrow,
            args.part,
            args.cx.loops.as_slice(),
            &*args.cx.throw_states,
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
    args: &mut CheckLoopBoundariesArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
    v_can_handle_loop: bool,
) -> Option<LoopRef> {
    let mut ignored_loop: Option<LoopRef> = None;
    for el in args.cx.loops.iter() {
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
    args: &mut CheckLoopBoundariesArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_>,
    ignored_loop: Option<&LoopRef>,
) -> bool {
    for l in (0..args.cx.loops.len()).rev() {
        let el = args.cx.loops[l].clone();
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

/// Arguments for [`entry_checks`].
pub(crate) struct EntryChecksArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8, 'a9, 'a10, 'a11> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub state: &'a4 mut PrintState,
    pub stack: &'a5 mut TranslateStack,
    pub ret_local: &'a6 StmtList,
    pub parent: Option<&'a7 GraphPartRef>,
    pub part_in_loop: &'a8 Option<GraphPartRef>,
    pub stop_part: &'a9 [GraphPartRef],
    pub stop_part_kind: &'a10 [StopPartKind],
    pub code: &'a11 Rc<dyn GraphSource>,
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
    args: EntryChecksArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_>,
) -> EntryOutcome {
    let EntryChecksArgs {
        graph,
        cx,
        state,
        stack,
        ret_local,
        parent,
        part_in_loop,
        stop_part,
        stop_part_kind,
        code,
    } = args;
    let Some(current_part) = part_in_loop.clone() else {
        return EntryOutcome::Break;
    };
    let local_data_ref = cx.local_data;
    let all_parts_ref = cx.all_parts;
    let Some(checked) = check_part_with_output(CheckPartWithOutputArgs {
        graph,
        cx,
        output: ret_local,
        stack,
        local_data: local_data_ref,
        prev: parent,
        part: &current_part,
        all_parts: all_parts_ref,
    }) else {
        return EntryOutcome::Break;
    };
    let part = checked;
    state.precontinue_commands = stmt_list_new();
    let local_line_start = cx.local_data.borrow().line_start_instruction();
    if check_loop_boundaries(CheckLoopBoundariesArgs {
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
    if check_stop_and_visited(CheckStopAndVisitedArgs {
        graph,
        cx,
        state,
        stop_part,
        stop_part_kind,
        ret_local,
        part: &part,
        code,
        local_line_start: local_line_start.as_ref(),
        stack,
    }) {
        return EntryOutcome::Break;
    }
    EntryOutcome::Proceed {
        part,
        local_line_start,
    }
}

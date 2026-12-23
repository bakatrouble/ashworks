// SPDX-License-Identifier: LGPL-3.0-or-later
//! Stop-part and visited-part handling of `printGraph`
//! (split of `Graph.java`; step-7 flip onto `StmtList`).

use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::hooks::loop_hooks::can_handle_visited;
use crate::graph::ir::Stmt;
use crate::graph::ir::print_arena::sl_extend_plain;
use crate::graph::ir::print_arena::{StmtList, sl_last, sl_len, sl_push};
use crate::graph::item_arena::SourceId;
use crate::graph::loops::loop_precontinue::ensure_part_label;
use crate::graph::print::print_state::{PrintCx, PrintState, is_exit_stmt};
use crate::graph::print::print_stmt_connected::stack_restore_connected_stmt;
use crate::graph::print::print_stmt_connected::stack_set_connected_stmt;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

/// Read-only inputs of [`check_stop_and_visited`].
pub(crate) struct CheckStopAndVisitedInputs<'a> {
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub ret_local: &'a StmtList,
    pub part: &'a GraphPartRef,
    pub code: &'a Rc<dyn GraphSource>,
    pub local_line_start: Option<&'a SourceId>,
}

pub(crate) fn check_stop_and_visited(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    state: &mut PrintState,
    stack: &mut TranslateStack,
    inputs: &CheckStopAndVisitedInputs<'_>,
) -> bool {
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let ret_local = inputs.ret_local;
    let part = inputs.part;
    let code = inputs.code;
    let local_line_start = inputs.local_line_start;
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
            let ld = cx.inputs.ir_ld();
            let dialect = cx.inputs.dialect();
            stack_set_connected_stmt(graph, stack, ret_local, 0);
            let drained =
                stack.script_end_drain_stmts(&ld.shared, &ld.state, dialect, graph.dialect.clone());
            sl_extend_plain(ret_local, drained);
            stack_restore_connected_stmt(graph, stack, ret_local);
        }
        return true;
    }

    let v_can_handle_visited = {
        let local_borrow = cx.inputs.local_data.borrow();
        can_handle_visited(graph, &*local_borrow, part)
    };
    if v_can_handle_visited {
        if contains_part(cx.output.visited, part) {
            // Goto to an already-visited part: ensure a label.
            let label_name = ensure_part_label(graph, cx, part, local_line_start.copied());
            sl_push(
                ret_local,
                Stmt::Goto {
                    label: label_name.map(Rc::from),
                    body: None,
                },
            );
            graph.goto_target_ips.insert(part.borrow().start);
            cx.inputs.local_data.borrow().gotos_used().set_val(true);
            return true;
        }
        cx.output.visited.push(part.clone());
        cx.output.part_codes.push((part.clone(), ret_local.clone()));
        let pos = i32::try_from(sl_len(ret_local)).unwrap_or(i32::MAX);
        cx.output.part_code_pos.push((part.clone(), pos));
    }
    false
}

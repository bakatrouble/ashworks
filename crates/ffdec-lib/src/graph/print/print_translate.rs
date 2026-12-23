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

use crate::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::{GraphSource, TranslatePartArgs};
use crate::graph::hooks::graph_hooks_base::{BaseCheckInputs, BaseCheckPartOutputInputs};
use crate::graph::hooks::hooks_dispatch::check;
use crate::graph::hooks::hooks_dispatch::check_part_output;
use crate::graph::hooks::hooks_dispatch::get_next_parts;
use crate::graph::ir::node::Node;
use crate::graph::ir::print_arena::{
    StmtList, empty_stmt_list, sl_extend_plain, sl_last, sl_len, sl_snapshot,
};
use crate::graph::item_arena::ItemId;
use crate::graph::loop_::LoopRef;
use crate::graph::print::print_state::{PrintCx, is_exit_stmt};
use crate::graph::print::print_stmt_connected::stack_restore_connected_stmt;
use crate::graph::print::print_stmt_connected::stack_set_connected_stmt;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

/// Arguments for [`translate_into_output`].
pub(crate) struct TranslateIntoOutputInputs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub stack: &'a mut TranslateStack,
    pub part: &'a GraphPartRef,
    pub current_ret: &'a StmtList,
    pub output: &'a StmtList,
    pub code: &'a Rc<dyn GraphSource>,
    pub linear_output_start: usize,
}

pub(crate) fn translate_into_output(args: TranslateIntoOutputInputs) -> Option<GraphPartRef> {
    let TranslateIntoOutputInputs {
        graph,
        cx,
        stack,
        part,
        current_ret,
        output,
        code,
        linear_output_start,
    } = args;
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
        let mut out_vec: Vec<ItemId> = Vec::new();
        stack.set_connected_output(
            sl_len(current_ret),
            Vec::new(),
            Some(cx.inputs.local_data.clone()),
        );
        let translate_result = code_ref.translate_part(TranslatePartArgs {
            output: &mut out_vec,
            graph,
            part,
            local_data: cx.inputs.local_data,
            stack,
            start: ip_start,
            end: part.borrow().end,
            static_operation: cx.inputs.static_operation,
            path: cx.inputs.path,
        });
        let connected_boxes: Vec<ItemId> = stack
            .take_connected_output()
            .unwrap_or_default()
            .into_iter()
            .map(Node::into_id)
            .collect();
        if stack.empty_pop_count > 0 {
            cx.inputs.has_empty_stack_pops.set_val(true);
        }
        // Legacy order: connected items first, then the
        // direct output items (the old restore put the
        // pending connected stream before the cell).
        let ld = cx.inputs.ir_ld();
        let dialect = cx.inputs.dialect();
        let mut all_ids = connected_boxes;
        all_ids.extend(out_vec);
        let stmts = stack.convert_queue_ir(&all_ids, &ld.shared, &ld.state, dialect);
        sl_extend_plain(output, stmts);
        match translate_result {
            Ok(()) => break,
            Err(ex) => {
                for candidate in cx.inputs.all_parts {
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
        && get_next_parts(graph, &*cx.inputs.local_data.borrow(), part).is_empty()
    {
        let last_is_exit = sl_last(output).is_some_and(|last| is_exit_stmt(&last));
        if !last_is_exit {
            // Legacy sequence: checkout, exit-item
            // append (finish-drains stack leftovers
            // ahead of the script end), restore.
            let ld = cx.inputs.ir_ld();
            let dialect = cx.inputs.dialect();
            stack_set_connected_stmt(graph, stack, output, sl_len(current_ret));
            let drained =
                stack.script_end_drain_stmts(&ld.shared, &ld.state, dialect, graph.dialect.clone());
            sl_extend_plain(output, drained);
            stack_restore_connected_stmt(graph, stack, output);
        }
    }
    None
}

/// Read-only inputs of [`translate_and_check`].
pub(crate) struct TranslateCheckInputs<'a> {
    pub part: &'a GraphPartRef,
    pub parent: Option<&'a GraphPartRef>,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub code: &'a Rc<dyn GraphSource>,
    pub linear_output_start: usize,
    pub current_loop: Option<&'a LoopRef>,
    pub recursion_level: i32,
}

/// Outcome of [`translate_and_check`].
pub(crate) enum TranslateOutcome {
    Restart(GraphPartRef),
    Proceed(bool),
}

/// Part-output check, translation (with restart),
/// and the `check` hook of one iteration.
pub(crate) fn translate_and_check(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    current_ret: &StmtList,
    last_translated_part: &mut Option<GraphPartRef>,
    inputs: &TranslateCheckInputs<'_>,
) -> TranslateOutcome {
    let part = inputs.part;
    let parent = inputs.parent;
    let stop_part = inputs.stop_part;
    let stop_part_kind = inputs.stop_part_kind;
    let code = inputs.code;
    let linear_output_start = inputs.linear_output_start;
    let current_loop = inputs.current_loop;
    let recursion_level = inputs.recursion_level;
    let output = empty_stmt_list();
    setup_connected_output(graph, stack, part, current_ret, &output);
    let stop = check_part_output(
        graph,
        cx,
        stack,
        &BaseCheckPartOutputInputs {
            current_ret,
            parent,
            part,
            stop_part,
            stop_part_kind,
            current_loop,
            recursion_level,
        },
    );
    let mut parse_next = true;
    if stop {
        parse_next = false;
    } else if let Some(restart) = translate_into_output(TranslateIntoOutputInputs {
        graph,
        cx,
        stack,
        part,
        current_ret,
        output: &output,
        code,
        linear_output_start,
    }) {
        return TranslateOutcome::Restart(restart);
    }
    if parse_next {
        if let Some(check_items) = check(
            graph,
            cx,
            stack,
            &BaseCheckInputs {
                current_ret,
                code,
                parent,
                part,
                stop_part,
                stop_part_kind,
                output: &output,
                current_loop,
            },
        ) {
            if !check_items.is_empty() {
                sl_extend_plain(current_ret, check_items);
            }
            parse_next = false;
        } else {
            let output_items = sl_snapshot(&output);
            sl_extend_plain(current_ret, output_items);
            *last_translated_part = Some(part.clone());
        }
    }
    TranslateOutcome::Proceed(parse_next)
}

/// Marks the current part on the command list and
/// wires the connected output.
fn setup_connected_output(
    graph: &mut GraphContext,
    stack: &mut TranslateStack,
    part: &GraphPartRef,
    current_ret: &StmtList,
    output: &StmtList,
) {
    current_ret.borrow().start_part(part.clone());
    {
        let marks = current_ret.borrow().current_parts().clone();
        let marks_snapshot: Vec<GraphPartRef> = marks.borrow().clone();
        output.borrow().start_parts(&marks_snapshot);
    }
    stack_set_connected_stmt(graph, stack, current_ret, 0);
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-print free helpers (split for the
//! layout limit).

use ffdec_graph::GraphContext;
use ffdec_graph::graph_part::GraphPartRef;
use ffdec_graph::hooks::loop_hooks::make_all_commands_stmt;
use ffdec_graph::ir::print_arena::sl_take_items;
use ffdec_graph::ir::process_ifs::process_ifs;
use ffdec_graph::ir::{ExprKind, Lit, Stmt};
use ffdec_graph::print::print_graph::print_graph_with_cx;
use ffdec_graph::print::print_inputs::PrintGraphInnerInputs;
use ffdec_graph::print::print_state::PrintCx;
use ffdec_graph::stop_part_kind::StopPartKind;
use ffdec_graph::translate_stack::TranslateStack;

/// Read-only inputs of [`Avm2Graph::check_try_finally_after`].
pub(super) struct FinallyAfterInputs<'a> {
    pub(super) finally_index: i32,
    pub(super) finally_exception: &'a Option<ash_abc_core::structured::Exception>,
    pub(super) switch_part: &'a Option<GraphPartRef>,
    pub(super) default_part: &'a Option<GraphPartRef>,
    pub(super) finally_part: &'a Option<GraphPartRef>,
    pub(super) inlined_finally: bool,
}

/// Mutable outputs of [`Avm2Graph::check_try_finally_after`].
pub(super) struct FinallyAfterOutputs<'a> {
    pub(super) after_part: &'a mut Option<GraphPartRef>,
    pub(super) ex_after_part: &'a mut Option<GraphPartRef>,
    pub(super) finally_as_unnamed: &'a mut bool,
    pub(super) try_stop_part: &'a mut Vec<GraphPartRef>,
    pub(super) try_stop_part_kind: &'a mut Vec<StopPartKind>,
}

/// Arguments for [`finally_print_finally`].
pub(super) struct FinallyPrintInputs<'a, 'b> {
    pub(super) graph: &'a mut GraphContext,
    pub(super) cx: &'a mut PrintCx<'b>,
    pub(super) stack: &'a mut TranslateStack,
    pub(super) finally_part: &'a Option<GraphPartRef>,
    pub(super) switch_part: &'a Option<GraphPartRef>,
    pub(super) stop_part: &'a [GraphPartRef],
    pub(super) stop_part_kind: &'a [StopPartKind],
}

/// Inlined-finally detection of
/// [`Avm2Graph::check_try_finally_print`].
pub(super) fn finally_items_inlined(items: &[Stmt]) -> bool {
    fn is_exception_value(value: &ffdec_graph::ir::ExprRef) -> bool {
        match &value.kind {
            ExprKind::Coerce { value: inner, .. } => is_exception_value(inner),
            ExprKind::Exception { .. } => true,
            _ => false,
        }
    }
    if !items
        .last()
        .is_some_and(|item| matches!(item, Stmt::Throw(_)))
    {
        return false;
    }
    for item in items {
        let empty_ok = match item {
            Stmt::TempAssign {
                value: Some(value), ..
            }
            | Stmt::AssignLocal {
                value: Some(value), ..
            } => is_exception_value(value),
            Stmt::Throw(_) => true,
            Stmt::Expr(expr) => matches!(expr.kind, ExprKind::Lit(Lit::Int(..))),
            _ => false,
        };
        if !empty_ok {
            return true;
        }
    }
    false
}

/// Try-part printing of
/// [`Avm2Graph::check_try_finally_print`].
pub(super) fn finally_print_try(
    graph: &mut GraphContext,
    cx: &mut PrintCx<'_>,
    stack: &mut TranslateStack,
    part: &GraphPartRef,
    try_stop_part: Vec<GraphPartRef>,
    try_stop_part_kind: Vec<StopPartKind>,
) -> Vec<Stmt> {
    let ret_cell = print_graph_with_cx(
        graph,
        cx,
        stack,
        &PrintGraphInnerInputs {
            parent_in: None,
            part_in: Some(part.clone()),
            stop_part_in: Some(try_stop_part),
            stop_part_kind_in: Some(try_stop_part_kind),
            ret_in: None,
            recursion_level: 0,
        },
    );
    let mut try_commands = sl_take_items(&ret_cell);
    make_all_commands_stmt(graph, cx, &mut try_commands, stack);
    process_ifs(&mut try_commands, graph.do_not_process_ifs);
    if try_commands.last().is_some_and(|item| {
        matches!(item, Stmt::Push { value: Some(value), .. } if matches!(value.kind, ExprKind::Lit(Lit::Int(..))))
    }) {
        try_commands.pop();
    }
    try_commands
}

/// Finally-part printing of
/// [`Avm2Graph::check_try_finally_print`].
pub(super) fn finally_print_finally(
    args: &mut FinallyPrintInputs,
    finally_commands: &mut Vec<Stmt>,
) {
    let mut finally_stop_part: Vec<GraphPartRef> = args.stop_part.to_vec();
    let mut finally_stop_part_kind: Vec<StopPartKind> = args.stop_part_kind.to_vec();
    if let Some(switch_ref) = args.switch_part {
        finally_stop_part.push(switch_ref.clone());
        finally_stop_part_kind.push(StopPartKind::Other);
    }
    if let Some(finally_ref) = args.finally_part {
        let ret_cell = print_graph_with_cx(
            &mut *args.graph,
            &mut *args.cx,
            &mut *args.stack,
            &PrintGraphInnerInputs {
                parent_in: None,
                part_in: Some(finally_ref.clone()),
                stop_part_in: Some(finally_stop_part),
                stop_part_kind_in: Some(finally_stop_part_kind),
                ret_in: None,
                recursion_level: 0,
            },
        );
        *finally_commands = sl_take_items(&ret_cell);
    }
}

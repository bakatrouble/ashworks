// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-print free helpers (split for the
//! layout limit).

use crate::graph::graph::GraphContext;
use crate::graph::graph::hooks::make_all_commands_stmt;
use crate::graph::graph::print_graph::print_graph_inner;
use crate::graph::graph::print_graph_args::PrintGraphInnerArgs;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::print_arena::sl_take_items;
use crate::ir::process_ifs::process_ifs;
use crate::ir::{ExprKind, Lit, Stmt};

/// Arguments for [`Avm2Graph::check_try_finally_after`].
pub(super) struct FinallyAfterArgs<'a, 'b, 'c, 'd, 'e, 'f, 'g, 'h, 'i, 'j, 'k, 'l> {
    pub(super) graph: &'a mut GraphContext,
    pub(super) cx: &'b mut PrintCx<'c>,
    pub(super) finally_index: i32,
    pub(super) finally_exception: &'d Option<ash_abc_core::structured::Exception>,
    pub(super) switch_part: &'e Option<GraphPartRef>,
    pub(super) default_part: &'f Option<GraphPartRef>,
    pub(super) finally_part: &'g Option<GraphPartRef>,
    pub(super) after_part: &'h mut Option<GraphPartRef>,
    pub(super) ex_after_part: &'i mut Option<GraphPartRef>,
    pub(super) inlined_finally: bool,
    pub(super) finally_as_unnamed: &'j mut bool,
    pub(super) try_stop_part: &'k mut Vec<GraphPartRef>,
    pub(super) try_stop_part_kind: &'l mut Vec<StopPartKind>,
}

/// Arguments for [`finally_print_finally`].
pub(super) struct FinallyPrintArgs<'a, 'b, 'c, 'd, 'e, 'f, 'g> {
    pub(super) graph: &'a mut GraphContext,
    pub(super) cx: &'b mut PrintCx<'c>,
    pub(super) stack: &'d mut TranslateStack,
    pub(super) finally_part: &'e Option<GraphPartRef>,
    pub(super) switch_part: &'f Option<GraphPartRef>,
    pub(super) stop_part: &'g [GraphPartRef],
    pub(super) stop_part_kind: &'g [StopPartKind],
}

/// Inlined-finally detection of
/// [`Avm2Graph::check_try_finally_print`].
pub(super) fn finally_items_inlined(items: &[Stmt]) -> bool {
    fn is_exception_value(value: &crate::ir::ExprRef) -> bool {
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
    let ret_cell = print_graph_inner(PrintGraphInnerArgs {
        graph,
        cx,
        stack_in: stack,
        parent_in: None,
        part_in: Some(part.clone()),
        stop_part_in: Some(try_stop_part),
        stop_part_kind_in: Some(try_stop_part_kind),
        ret_in: None,
        recursion_level: 0,
    });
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
    args: &mut FinallyPrintArgs<'_, '_, '_, '_, '_, '_, '_>,
    finally_commands: &mut Vec<Stmt>,
) {
    let mut finally_stop_part: Vec<GraphPartRef> = args.stop_part.to_vec();
    let mut finally_stop_part_kind: Vec<StopPartKind> = args.stop_part_kind.to_vec();
    if let Some(switch_ref) = args.switch_part {
        finally_stop_part.push(switch_ref.clone());
        finally_stop_part_kind.push(StopPartKind::Other);
    }
    if let Some(finally_ref) = args.finally_part {
        let ret_cell = print_graph_inner(PrintGraphInnerArgs {
            graph: &mut *args.graph,
            cx: &mut *args.cx,
            stack_in: &mut *args.stack,
            parent_in: None,
            part_in: Some(finally_ref.clone()),
            stop_part_in: Some(finally_stop_part),
            stop_part_kind_in: Some(finally_stop_part_kind),
            ret_in: None,
            recursion_level: 0,
        });
        *finally_commands = sl_take_items(&ret_cell);
    }
}

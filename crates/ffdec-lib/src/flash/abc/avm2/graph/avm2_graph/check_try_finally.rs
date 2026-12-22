// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-printing split of `checkTry` (Java
//! `finallyException != null` branch).

use crate::graph::graph::print_graph_args::PrintGraphInnerArgs;
use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::ir::print_arena::sl_take_items;
use crate::ir::{ExprKind, Lit, Stmt};

use super::Avm2Graph;
use super::FINALLY_KIND_STACK_BASED;
use super::FINALLY_KIND_UNKNOWN;
use super::selector_saves::remove_finally_selector_saves;
use crate::graph::graph::hooks::make_all_commands_stmt;
use crate::graph::graph::print_graph::print_graph_inner;
use crate::graph::graph::translate_part::translate_part;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::alloc_current;
use crate::graph::scope_stack::ScopeStack;
use crate::ir::process_ifs::process_ifs;

/// Shared state between `check_try_detect` and the
/// extracted finally-printing branch.
pub(super) struct FinallyCtx {
    /// Finally exception index.
    pub(super) finally_index: i32,
    /// Finally exception, if any.
    pub(super) finally_exception: Option<ash_abc_core::structured::Exception>,
    /// Try commands in/out.
    pub(super) try_commands: Vec<Stmt>,
    /// Finally commands in/out.
    pub(super) finally_commands: Vec<Stmt>,
    /// Finally target items in/out.
    pub(super) finally_target_items: Vec<Stmt>,
    /// Inlined-finally flag in/out.
    pub(super) inlined_finally: bool,
    /// Finally-as-unnamed-exception flag in/out.
    pub(super) finally_as_unnamed: bool,
    /// Default part in/out.
    pub(super) default_part: Option<GraphPartRef>,
    /// Finally part in/out.
    pub(super) finally_part: Option<GraphPartRef>,
    /// After part in/out.
    pub(super) after_part: Option<GraphPartRef>,
    /// Exception-after part in/out.
    pub(super) ex_after_part: Option<GraphPartRef>,
}

struct FinallySetup {
    finally_index: i32,
    finally_exception: Option<ash_abc_core::structured::Exception>,
    finally_commands: Vec<Stmt>,
    finally_target_items: Vec<Stmt>,
    inlined_finally: bool,
    finally_as_unnamed: bool,
    default_part: Option<GraphPartRef>,
    after_part: Option<GraphPartRef>,
    ex_after_part: Option<GraphPartRef>,
    switch_part: Option<GraphPartRef>,
    finally_try_target_part: Option<GraphPartRef>,
    finally_part: Option<GraphPartRef>,
}

fn phase_finally_setup(cx: &PrintCx<'_>, ctx: &mut FinallyCtx) -> FinallySetup {
    let finally_index = ctx.finally_index;
    let finally_exception = ctx.finally_exception.clone();
    let finally_commands = std::mem::take(&mut ctx.finally_commands);
    let finally_target_items = std::mem::take(&mut ctx.finally_target_items);
    let inlined_finally = ctx.inlined_finally;
    let finally_as_unnamed = ctx.finally_as_unnamed;
    let mut default_part = ctx.default_part.take();
    let after_part = ctx.after_part.take();
    let ex_after_part = ctx.ex_after_part.take();
    let switch_part = {
        let borrowed = cx.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .and_then(|data| data.ignored_switches.get(&finally_index).cloned())
    };
    if switch_part.is_some() {
        let borrowed = cx.local_data.borrow();
        if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
            default_part = data.default_parts.get(&finally_index).cloned();
        }
    }
    {
        let mut borrowed = cx.local_data.borrow_mut();
        if let Some(data) = borrowed.as_any_mut().downcast_mut::<Avm2LocalData>() {
            data.finally_index_to_default_graph_part
                .insert(finally_index, default_part.clone());
        }
    }
    let finally_try_target_part = {
        let borrowed = cx.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .and_then(|data| data.finally_target_parts.get(&finally_index).cloned())
    };
    let finally_part: Option<GraphPartRef> = if switch_part.is_some() {
        let borrowed = cx.local_data.borrow();
        borrowed
            .as_any()
            .downcast_ref::<Avm2LocalData>()
            .and_then(|data| data.finally_body_parts.get(&finally_index).cloned())
    } else {
        finally_try_target_part
            .as_ref()
            .and_then(|target| target.borrow().next_parts.first().cloned())
    };
    FinallySetup {
        finally_index,
        finally_exception,
        finally_commands,
        finally_target_items,
        inlined_finally,
        finally_as_unnamed,
        default_part,
        after_part,
        ex_after_part,
        switch_part,
        finally_try_target_part,
        finally_part,
    }
}

use super::check_try_finally_args::CheckTryFinallyPrintArgs;

impl Avm2Graph {
    /// Java `checkTry` finally branch.
    #[expect(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        reason = "threaded values cross call layers unchanged; no bundle covers this working set"
    )]
    pub(super) fn check_try_finally_print(
        &self,
        args: CheckTryFinallyPrintArgs<'_, '_, '_, '_, '_, '_, '_, '_>,
    ) {
        let CheckTryFinallyPrintArgs {
            graph,
            cx,
            stack,
            part,
            stop_part,
            stop_part_kind,
            ctx,
        } = args;
        let mut try_commands: Vec<Stmt>;
        let FinallySetup {
            finally_index,
            finally_exception,
            mut finally_commands,
            mut finally_target_items,
            mut inlined_finally,
            mut finally_as_unnamed,
            default_part,
            mut after_part,
            mut ex_after_part,
            switch_part,
            finally_try_target_part,
            finally_part,
        } = phase_finally_setup(cx, ctx);
        if let Some(finally_target) = &finally_try_target_part {
            let mut st2 = stack.clone();
            st2.clear();
            st2.push(alloc_current(Box::new(ExceptionAvm2Item::new(
                crate::helpers::expect_some(finally_exception.clone(), "finally present"),
            ))));
            let cell2: Rc<RefCell<dyn BaseLocalData>> = {
                let borrowed = cx.local_data.borrow();
                let data = crate::helpers::expect_some(
                    borrowed.as_any().downcast_ref::<Avm2LocalData>(),
                    "avm2 local data",
                );
                let mut copy = Avm2LocalData::from_other(data);
                copy.local_scope_stack = Rc::new(RefCell::new(ScopeStack::allowing_empty()));
                Rc::new(RefCell::new(copy))
            };
            let mut target_boxes: Vec<ItemId> = Vec::new();
            let translated = translate_part(
                graph,
                &mut target_boxes,
                &cell2,
                finally_target,
                &mut st2,
                cx.static_operation,
                cx.path,
            );
            if translated.is_err() {
                finally_target_items.clear();
            } else {
                let ld = cell2.borrow().ir_local_data();
                finally_target_items =
                    st2.convert_queue_ir(&target_boxes, &ld, crate::ir::Dialect::As3);
            }
        }
        if !finally_target_items.is_empty()
            && finally_target_items
                .last()
                .is_some_and(|item| matches!(item, Stmt::Throw(_)))
        {
            fn is_exception_value(value: &crate::ir::ExprRef) -> bool {
                match &value.kind {
                    ExprKind::Coerce { value: inner, .. } => is_exception_value(inner),
                    ExprKind::Exception { .. } => true,
                    _ => false,
                }
            }
            let mut is_empty = true;
            for item in &finally_target_items {
                let empty_ok = match item {
                    Stmt::TempAssign {
                        value: Some(value), ..
                    }
                    | Stmt::AssignLocal {
                        value: Some(value), ..
                    } => is_exception_value(value),
                    Stmt::Throw(_) => true,
                    Stmt::Expr(expr) => {
                        matches!(expr.kind, ExprKind::Lit(Lit::Int(..)))
                    }
                    _ => false,
                };
                if !empty_ok {
                    is_empty = false;
                    break;
                }
            }
            if !is_empty {
                inlined_finally = true;
            }
        }
        let mut try_stop_part: Vec<GraphPartRef> = stop_part.to_vec();
        let mut try_stop_part_kind: Vec<StopPartKind> = stop_part_kind.to_vec();
        if let Some(part_ref) = &finally_part {
            try_stop_part.push(part_ref.clone());
            try_stop_part_kind.push(StopPartKind::Other);
        }
        if let Some(part_ref) = &default_part {
            try_stop_part.push(part_ref.clone());
            try_stop_part_kind.push(StopPartKind::Other);
        }
        if after_part.is_none() {
            let borrowed = cx.local_data.borrow();
            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                let data_copy = Avm2LocalData::from_other(data);
                drop(borrowed);
                after_part = self.search_first_part_outside_try_catch(
                    graph,
                    &data_copy,
                    &crate::helpers::expect_some(finally_exception.clone(), "finally present"),
                    cx.loops,
                    cx.all_parts,
                );
            }
        }
        if let Some(after) = &after_part {
            try_stop_part.push(after.clone());
            try_stop_part_kind.push(StopPartKind::Other);
        }
        if switch_part.is_some() {
            after_part.clone_from(&default_part);
        } else {
            if !inlined_finally {
                after_part = None;
            }
            let kind = {
                let borrowed = cx.local_data.borrow();
                borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .and_then(|data| data.finally_kinds.get(&finally_index).copied())
            };
            finally_as_unnamed = kind == Some(FINALLY_KIND_UNKNOWN);
        }
        {
            let borrowed = cx.local_data.borrow();
            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>()
                && let Some(push_default) = data.push_default_part.get(&finally_index)
            {
                ex_after_part = Some(push_default.clone());
                try_stop_part.push(push_default.clone());
                try_stop_part_kind.push(StopPartKind::Other);
            }
        }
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
        try_commands = sl_take_items(&ret_cell);
        make_all_commands_stmt(graph, cx, &mut try_commands, stack);
        process_ifs(&mut try_commands, graph.do_not_process_ifs);
        if try_commands.last().is_some_and(|item| {
            matches!(item, Stmt::Push { value: Some(value), .. } if matches!(value.kind, ExprKind::Lit(Lit::Int(..))))
        }) {
            try_commands.pop();
        }
        let mut finally_stop_part: Vec<GraphPartRef> = stop_part.to_vec();
        let mut finally_stop_part_kind: Vec<StopPartKind> = stop_part_kind.to_vec();
        if let Some(switch_ref) = &switch_part {
            finally_stop_part.push(switch_ref.clone());
            finally_stop_part_kind.push(StopPartKind::Other);
        }
        if let Some(finally_ref) = &finally_part {
            let ret_cell = print_graph_inner(PrintGraphInnerArgs {
                graph,
                cx,
                stack_in: stack,
                parent_in: None,
                part_in: Some(finally_ref.clone()),
                stop_part_in: Some(finally_stop_part),
                stop_part_kind_in: Some(finally_stop_part_kind),
                ret_in: None,
                recursion_level: 0,
            });
            finally_commands = sl_take_items(&ret_cell);
        }
        if let Some(switch_ref) = &switch_part {
            let finally_kind = {
                let borrowed = cx.local_data.borrow();
                borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .and_then(|data| data.finally_kinds.get(&finally_index).copied())
            };
            if finally_kind == Some(FINALLY_KIND_STACK_BASED) {
                let borrowed = cx.local_data.borrow();
                if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                    let data_copy = Avm2LocalData::from_other(data);
                    drop(borrowed);
                    remove_finally_selector_saves(
                        self,
                        graph,
                        &mut finally_commands,
                        &data_copy,
                        switch_ref,
                        cx.all_parts,
                    );
                }
            }
            let mut switch_boxes: Vec<ItemId> = Vec::new();
            let translated = translate_part(
                graph,
                &mut switch_boxes,
                cx.local_data,
                switch_ref,
                stack,
                cx.static_operation,
                cx.path,
            );
            if translated.is_err() {
                finally_commands.clear();
            } else {
                let ld = cx.ir_ld();
                let converted = stack.convert_queue_ir(&switch_boxes, &ld, crate::ir::Dialect::As3);
                finally_commands.extend(converted);
            }
            if finally_commands.last().is_some_and(|item| {
                matches!(item, Stmt::TempAssign { value: Some(value), .. } if matches!(value.kind, ExprKind::Pop(..)))
            }) {
                finally_commands.pop();
            }
            stack.pop();
            stack.pop();
        }
        ctx.try_commands = try_commands;
        ctx.finally_commands = finally_commands;
        ctx.finally_target_items = finally_target_items;
        ctx.inlined_finally = inlined_finally;
        ctx.finally_as_unnamed = finally_as_unnamed;
        ctx.default_part = default_part;
        ctx.finally_part = finally_part;
        ctx.after_part = after_part;
        ctx.ex_after_part = ex_after_part;
    }
}

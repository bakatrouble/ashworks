// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-printing split of `checkTry` (Java
//! `finallyException != null` branch).

use std::cell::RefCell;
use std::rc::Rc;

use super::finally_setup::{FinallyPhaseResult, phase_finally_setup};
use crate::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::abc::avm2_local_data::Avm2LocalData;
use ffdec_graph::GraphContext;
use ffdec_graph::base_local_data::BaseLocalData;
use ffdec_graph::graph_part::GraphPartRef;
use ffdec_graph::ir::{ExprKind, Stmt};
use ffdec_graph::print::print_state::PrintCx;
use ffdec_graph::stop_part_kind::StopPartKind;
use ffdec_graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::FINALLY_KIND_STACK_BASED;
use super::FINALLY_KIND_UNKNOWN;
use super::selector_saves::remove_finally_selector_saves;
use ffdec_graph::item_arena::ItemId;
use ffdec_graph::item_arena::alloc_current;
use ffdec_graph::scope_stack::ScopeStack;
use ffdec_graph::structure::translate_part::translate_part;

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

use super::check_try_finally_print_inputs::CheckTryFinallyPrintInputs;
use super::finally_printing::{
    FinallyAfterInputs, FinallyAfterOutputs, FinallyPrintInputs, finally_items_inlined,
    finally_print_finally, finally_print_try,
};

impl Avm2Graph {
    /// Java `checkTry` finally branch.
    pub(super) fn check_try_finally_print(&self, args: CheckTryFinallyPrintInputs) {
        let CheckTryFinallyPrintInputs {
            graph,
            cx,
            stack,
            part,
            stop_part,
            stop_part_kind,
            ctx,
        } = args;
        let FinallyPhaseResult {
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
            Self::check_try_finally_target(
                graph,
                cx,
                stack,
                finally_exception.as_ref(),
                finally_target,
                &mut finally_target_items,
            );
        }
        if finally_items_inlined(&finally_target_items) {
            inlined_finally = true;
        }
        let mut try_stop_part: Vec<GraphPartRef> = stop_part.to_vec();
        let mut try_stop_part_kind: Vec<StopPartKind> = stop_part_kind.to_vec();
        self.check_try_finally_after(
            &mut *graph,
            &mut *cx,
            &FinallyAfterInputs {
                finally_index,
                finally_exception: &finally_exception,
                switch_part: &switch_part,
                default_part: &default_part,
                finally_part: &finally_part,
                inlined_finally,
            },
            &mut FinallyAfterOutputs {
                after_part: &mut after_part,
                ex_after_part: &mut ex_after_part,
                finally_as_unnamed: &mut finally_as_unnamed,
                try_stop_part: &mut try_stop_part,
                try_stop_part_kind: &mut try_stop_part_kind,
            },
        );
        let try_commands =
            finally_print_try(graph, cx, stack, part, try_stop_part, try_stop_part_kind);
        finally_print_finally(
            &mut FinallyPrintInputs {
                graph: &mut *graph,
                cx: &mut *cx,
                stack: &mut *stack,
                finally_part: &finally_part,
                switch_part: &switch_part,
                stop_part,
                stop_part_kind,
            },
            &mut finally_commands,
        );
        if let Some(switch_ref) = &switch_part {
            self.check_try_finally_switch(
                graph,
                cx,
                stack,
                finally_index,
                switch_ref,
                &mut finally_commands,
            );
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

    /// Finally-target translation of
    /// [`Self::check_try_finally_print`].
    fn check_try_finally_target(
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        finally_exception: Option<&ash_abc_core::structured::Exception>,
        finally_target: &GraphPartRef,
        finally_target_items: &mut Vec<Stmt>,
    ) {
        let mut st2 = stack.clone();
        st2.clear();
        st2.push(alloc_current(Box::new(ExceptionAvm2Item::new(
            ffdec_swf::helpers::expect_some(finally_exception.cloned(), "finally present"),
        ))));
        let cell2: Rc<RefCell<dyn BaseLocalData>> = {
            let borrowed = cx.inputs.local_data.borrow();
            let data = ffdec_swf::helpers::expect_some(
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
            cx.inputs.static_operation,
            cx.inputs.path,
        );
        if translated.is_err() {
            finally_target_items.clear();
        } else {
            let ld = cell2.borrow().ir_local_data();
            *finally_target_items = st2.convert_queue_ir(
                &target_boxes,
                &ld.shared,
                &ld.state,
                ffdec_graph::ir::Dialect::As3,
            );
        }
    }

    /// After-part resolution of
    /// [`Self::check_try_finally_print`].
    fn check_try_finally_after(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        inputs: &FinallyAfterInputs<'_>,
        outputs: &mut FinallyAfterOutputs<'_>,
    ) {
        if let Some(part_ref) = inputs.finally_part {
            outputs.try_stop_part.push(part_ref.clone());
            outputs.try_stop_part_kind.push(StopPartKind::Other);
        }
        if let Some(part_ref) = inputs.default_part {
            outputs.try_stop_part.push(part_ref.clone());
            outputs.try_stop_part_kind.push(StopPartKind::Other);
        }
        if outputs.after_part.is_none() {
            let borrowed = cx.inputs.local_data.borrow();
            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                let data_copy = Avm2LocalData::from_other(data);
                drop(borrowed);
                *outputs.after_part = self.search_first_part_outside_try_catch(
                    graph,
                    &data_copy,
                    &ffdec_swf::helpers::expect_some(
                        inputs.finally_exception.clone(),
                        "finally present",
                    ),
                    cx.output.loops,
                    cx.inputs.all_parts,
                );
            }
        }
        if let Some(after) = &*outputs.after_part {
            outputs.try_stop_part.push(after.clone());
            outputs.try_stop_part_kind.push(StopPartKind::Other);
        }
        if inputs.switch_part.is_some() {
            outputs.after_part.clone_from(inputs.default_part);
        } else {
            if !inputs.inlined_finally {
                *outputs.after_part = None;
            }
            let kind = {
                let borrowed = cx.inputs.local_data.borrow();
                borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .and_then(|data| data.finally_kinds.get(&inputs.finally_index).copied())
            };
            *outputs.finally_as_unnamed = kind == Some(FINALLY_KIND_UNKNOWN);
        }
        {
            let borrowed = cx.inputs.local_data.borrow();
            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>()
                && let Some(push_default) = data.push_default_part.get(&inputs.finally_index)
            {
                *outputs.ex_after_part = Some(push_default.clone());
                outputs.try_stop_part.push(push_default.clone());
                outputs.try_stop_part_kind.push(StopPartKind::Other);
            }
        }
    }

    /// Switch-finally handling of
    /// [`Self::check_try_finally_print`].
    fn check_try_finally_switch(
        &self,
        graph: &mut GraphContext,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        finally_index: i32,
        switch_ref: &GraphPartRef,
        finally_commands: &mut Vec<Stmt>,
    ) {
        let finally_kind = {
            let borrowed = cx.inputs.local_data.borrow();
            borrowed
                .as_any()
                .downcast_ref::<Avm2LocalData>()
                .and_then(|data| data.finally_kinds.get(&finally_index).copied())
        };
        if finally_kind == Some(FINALLY_KIND_STACK_BASED) {
            let borrowed = cx.inputs.local_data.borrow();
            if let Some(data) = borrowed.as_any().downcast_ref::<Avm2LocalData>() {
                let data_copy = Avm2LocalData::from_other(data);
                drop(borrowed);
                remove_finally_selector_saves(
                    self,
                    graph,
                    finally_commands,
                    &data_copy,
                    switch_ref,
                    cx.inputs.all_parts,
                );
            }
        }
        let mut switch_boxes: Vec<ItemId> = Vec::new();
        let translated = translate_part(
            graph,
            &mut switch_boxes,
            cx.inputs.local_data,
            switch_ref,
            stack,
            cx.inputs.static_operation,
            cx.inputs.path,
        );
        if translated.is_err() {
            finally_commands.clear();
        } else {
            let ld = cx.inputs.ir_ld();
            let converted = stack.convert_queue_ir(
                &switch_boxes,
                &ld.shared,
                &ld.state,
                ffdec_graph::ir::Dialect::As3,
            );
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
}

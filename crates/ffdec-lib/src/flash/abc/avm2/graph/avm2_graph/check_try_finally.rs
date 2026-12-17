// SPDX-License-Identifier: LGPL-3.0-or-later
//! Finally-printing split of `checkTry` (Java
//! `finallyException != null` branch).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::abc::avm2::model::clauses::exception_avm2_item::ExceptionAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::throw_avm2_item::ThrowAvm2Item;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::cmd_list::cmd_take_items;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::Avm2Graph;
use super::FINALLY_KIND_STACK_BASED;
use super::FINALLY_KIND_UNKNOWN;
use super::selector_saves::remove_finally_selector_saves;

/// Shared state between `check_try_detect` and the
/// extracted finally-printing branch.
pub(super) struct FinallyCtx {
    /// Finally exception index.
    pub(super) finally_index: i32,
    /// Finally exception, if any.
    pub(super) finally_exception: Option<abc::structured::Exception>,
    /// Try commands in/out.
    pub(super) try_commands: Vec<Box<dyn GraphTargetItem>>,
    /// Finally commands in/out.
    pub(super) finally_commands: Vec<Box<dyn GraphTargetItem>>,
    /// Finally target items in/out.
    pub(super) finally_target_items: Vec<Box<dyn GraphTargetItem>>,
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

impl Avm2Graph {
    /// Java `checkTry` finally branch.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::expect_used,
        reason = "faithful port of the Java finally-printing branch; expects guard the finally/local-data branches checked above"
    )]
    pub(super) fn check_try_finally_print(
        &self,
        graph: &mut Graph,
        cx: &mut PrintCx<'_>,
        stack: &mut TranslateStack,
        part: &GraphPartRef,
        stop_part: &[GraphPartRef],
        stop_part_kind: &[StopPartKind],
        ctx: &mut FinallyCtx,
    ) {
        let finally_index = ctx.finally_index;
        let finally_exception = ctx.finally_exception.clone();
        let mut try_commands: Vec<Box<dyn GraphTargetItem>>;
        let mut finally_commands = std::mem::take(&mut ctx.finally_commands);
        let mut finally_target_items = std::mem::take(&mut ctx.finally_target_items);
        let mut inlined_finally = ctx.inlined_finally;
        let mut finally_as_unnamed = ctx.finally_as_unnamed;
        let mut default_part = ctx.default_part.take();

        let mut after_part = ctx.after_part.take();
        let mut ex_after_part = ctx.ex_after_part.take();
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

        if let Some(finally_target) = &finally_try_target_part {
            let mut st2 = stack.clone();
            st2.clear();
            st2.push(Box::new(ExceptionAvm2Item::new(
                finally_exception.clone().expect("finally present"),
            )));
            let cell2: Rc<RefCell<dyn BaseLocalData>> = {
                let borrowed = cx.local_data.borrow();
                let data = borrowed
                    .as_any()
                    .downcast_ref::<Avm2LocalData>()
                    .expect("avm2 local data");
                let mut copy = Avm2LocalData::from_other(data);
                copy.local_scope_stack = Rc::new(RefCell::new(
                    crate::graph::scope_stack::ScopeStack::allowing_empty(),
                ));
                Rc::new(RefCell::new(copy))
            };
            let translated = graph.translate_part(
                &mut finally_target_items,
                &cell2,
                finally_target,
                &mut st2,
                cx.static_operation,
                cx.path,
            );
            if translated.is_err() {
                finally_target_items.clear();
            }
        }
        if !finally_target_items.is_empty()
            && finally_target_items
                .last()
                .is_some_and(|item| item.as_any().downcast_ref::<ThrowAvm2Item>().is_some())
        {
            let mut is_empty = true;
            for item in &finally_target_items {
                let any = item.as_any();
                if let Some(set_temp) = any.downcast_ref::<SetTemporaryItem>() {
                    let value_ok = set_temp.value().is_some_and(|value| {
                        value
                            .get_not_coerced()
                            .as_any()
                            .downcast_ref::<ExceptionAvm2Item>()
                            .is_some()
                    });
                    if !value_ok {
                        is_empty = false;
                        break;
                    }
                } else if let Some(set_local) = any.downcast_ref::<SetLocalAvm2Item>() {
                    let value_ok = set_local.get_value().is_some_and(|value| {
                        value
                            .get_not_coerced()
                            .as_any()
                            .downcast_ref::<ExceptionAvm2Item>()
                            .is_some()
                    });
                    if !value_ok {
                        is_empty = false;
                        break;
                    }
                } else if any.downcast_ref::<ThrowAvm2Item>().is_some()
                    || any.downcast_ref::<IntegerValueAvm2Item>().is_some()
                {
                    // empty
                } else {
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
                    &finally_exception.clone().expect("finally present"),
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

        let ret_cell = graph.print_graph_inner(
            cx,
            stack,
            None,
            Some(part.clone()),
            Some(try_stop_part),
            Some(try_stop_part_kind),
            None,
            0,
        );
        try_commands = cmd_take_items(&ret_cell);
        graph.make_all_commands(&mut try_commands, stack);
        graph.process_ifs(&mut try_commands);
        if try_commands.last().is_some_and(|item| {
            item.as_any().downcast_ref::<PushItem>().is_some()
                && item.base().value.as_ref().is_some_and(|value| {
                    value
                        .as_any()
                        .downcast_ref::<IntegerValueAvm2Item>()
                        .is_some()
                })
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
            let ret_cell = graph.print_graph_inner(
                cx,
                stack,
                None,
                Some(finally_ref.clone()),
                Some(finally_stop_part),
                Some(finally_stop_part_kind),
                None,
                0,
            );
            finally_commands = cmd_take_items(&ret_cell);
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
            let translated = graph.translate_part(
                &mut finally_commands,
                cx.local_data,
                switch_ref,
                stack,
                cx.static_operation,
                cx.path,
            );
            if translated.is_err() {
                finally_commands.clear();
            }
            if finally_commands.last().is_some_and(|item| {
                item.as_any()
                    .downcast_ref::<SetTemporaryItem>()
                    .is_some_and(|set_temp| {
                        set_temp
                            .value()
                            .is_some_and(|value| value.as_any().downcast_ref::<PopItem>().is_some())
                    })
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

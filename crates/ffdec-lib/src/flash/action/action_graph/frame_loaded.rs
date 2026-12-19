// SPDX-License-Identifier: LGPL-3.0-or-later
//! Frame-loaded boolean branch resolution (split
//! from `final_process` for the layout gate).

use crate::flash::EcmaValue;
use crate::flash::action::special::ActionStore;
use crate::flash::ecma::{to_boolean, to_number_as2};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::true_item::TrueItem;

use super::super::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem;
use super::super::model::define_local_action_item::DefineLocalActionItem;
use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::model::get_variable_action_item::GetVariableActionItem;
use super::super::model::set_variable_action_item::SetVariableActionItem;
use super::super::swf4::push::PushValue;
use super::ActionGraph;

type ItemList = Vec<Box<dyn GraphTargetItem>>;

/// Collects direct-value string constants under an
/// item (Java allocateFrameLoadedFlag visitor, which
/// checks each item and recurses into its subs).
pub(super) fn collect_direct_strings(
    item: &dyn GraphTargetItem,
    reserved: &mut std::collections::HashSet<String>,
) {
    if let Some(dv) = item.as_any().downcast_ref::<DirectValueActionItem>()
        && dv.is_string()
        && let Some(text) = dv.get_as_string()
    {
        reserved.insert(text);
    }
    for sub in item.get_all_sub_items() {
        collect_direct_strings(sub.as_ref(), reserved);
    }
}

impl ActionGraph {
    /// Copies the AS2 final-process state (max temp
    /// index, frame-loaded reserved names, register
    /// reads) into captured final-process data for the
    /// IR boundary (FLEX-282 AS2 seam).
    pub fn capture_final_extras(
        &self,
        data: &mut crate::flash::final_process_local_data::FinalProcessLocalData,
    ) {
        data.as2_max_temp_index = *self.max_temp_index.borrow();
        if let Some(scope) = self.frame_loaded_scope.borrow().as_ref() {
            let mut reserved = std::collections::HashSet::new();
            for item in scope {
                collect_direct_strings(item.as_ref(), &mut reserved);
            }
            data.as2_frame_loaded_reserved_names = reserved;
        }
        if let Some(usage) = self.get_register_usage() {
            data.as2_register_reads = usage.reads_by_address();
        }
        data.as2_shared_operand_stack = *self.shares_operand_stack.borrow();
        data.as2_reg_names
            .clone_from(&self.source.register_names.borrow());
    }
}

pub(super) fn has_frame_loaded_boolean_value(
    version: i32,
    item: &dyn GraphTargetItem,
    value: bool,
) -> bool {
    if item.as_any().downcast_ref::<TrueItem>().is_some()
        || item.as_any().downcast_ref::<FalseItem>().is_some()
    {
        return item.as_any().downcast_ref::<TrueItem>().is_some() == value;
    }
    let Some(literal) = item.as_any().downcast_ref::<DirectValueActionItem>() else {
        return false;
    };
    let kind_ok = matches!(
        literal.value,
        PushValue::Bool(_) | PushValue::Int(_) | PushValue::Double(_) | PushValue::Float(_)
    ) || literal.is_string();
    if literal.is_variable_computed() || !kind_ok {
        return false;
    }
    let result = literal.get_result().unwrap_or(EcmaValue::Undefined);
    if version <= 4 {
        let number = to_number_as2(&result);
        return (!number.is_nan() && number != 0.0) == value;
    }
    to_boolean(&result) == value
}

#[allow(
    clippy::expect_used,
    reason = "Java dereferences the triple validated by matches_frame_loaded_triple"
)]
pub(super) fn resolve_frame_loaded_boolean_branches(state: &ActionGraph, list: &mut ItemList) {
    let mut i = 0usize;
    while i + 2 < list.len() {
        let skip = !matches_frame_loaded_triple(state, list, i);
        if skip {
            i += 1;
            continue;
        }
        // Materialize or fold (Java two shapes).
        let branch = list[i + 2].as_any().downcast_ref::<IfItem>().cloned();
        let Some(branch) = branch else {
            i += 1;
            continue;
        };
        if !branch.on_false.is_empty() {
            let name = state.allocate_frame_loaded_flag();
            let saved = list[i]
                .as_any()
                .downcast_ref::<PushItem>()
                .and_then(|push| push.value())
                .map_or_else(
                    || list[i].clone_box(),
                    crate::graph::graph_target_item::GraphTargetItem::clone_box,
                );
            let (replacement, loaded_frame, loaded_src, loaded_line) = {
                let loaded = list[i + 1]
                    .as_any()
                    .downcast_ref::<IfFrameLoadedActionItem>()
                    .expect("checked triple");
                let body = loaded.get_actions();
                let replacement = body.get(1).map_or_else(
                    || body[1].clone_box(),
                    |item| match item.as_any().downcast_ref::<PushItem>() {
                        Some(push) => push.value().map_or_else(
                            || item.clone_box(),
                            crate::graph::graph_target_item::GraphTargetItem::clone_box,
                        ),
                        None => item.clone_box(),
                    },
                );
                (
                    replacement,
                    loaded.get_frame().clone_box(),
                    loaded.base().src.clone(),
                    loaded.base().line_start_item.clone(),
                )
            };
            let name_item: Box<dyn GraphTargetItem> = Box::new(DirectValueActionItem::new_value(
                PushValue::Str(name.clone()),
            ));
            list[i] = Box::new(DefineLocalActionItem::new(
                saved.base().src.clone(),
                saved.base().line_start_item.clone(),
                name_item.clone_box(),
                Some(saved),
            ));
            let set_var = SetVariableActionItem::new(
                replacement.base().src.clone(),
                replacement.base().line_start_item.clone(),
                name_item,
                replacement,
            );
            let new_loaded = IfFrameLoadedActionItem::new(
                loaded_frame,
                vec![Box::new(set_var)],
                loaded_src,
                loaded_line,
            );
            list[i + 1] = Box::new(new_loaded);
            let condition_src = branch.expression.base().src.clone();
            let condition_line = branch.expression.base().line_start_item.clone();
            if let Some(if_item) = list[i + 2].as_any_mut().downcast_mut::<IfItem>() {
                if_item.expression = Box::new(GetVariableActionItem::new(
                    condition_src,
                    condition_line,
                    Box::new(DirectValueActionItem::new_value(PushValue::Str(name))),
                ));
            }
            i += 1;
            continue;
        }
        let loaded = list[i + 1]
            .as_any()
            .downcast_ref::<IfFrameLoadedActionItem>()
            .expect("checked triple");
        let folded = IfFrameLoadedActionItem::new(
            loaded.get_frame().clone_box(),
            branch.on_true,
            loaded.base().src.clone(),
            loaded.base().line_start_item.clone(),
        );
        list[i] = Box::new(folded);
        list.remove(i + 1);
        list.remove(i + 1);
    }
}

fn matches_frame_loaded_triple(state: &ActionGraph, list: &ItemList, i: usize) -> bool {
    let Some(push) = list[i].as_any().downcast_ref::<PushItem>() else {
        return false;
    };
    let Some(saved) = push.value() else {
        return false;
    };
    if !has_frame_loaded_boolean_value(state.source.version, saved, false) {
        return false;
    }
    let Some(loaded) = list[i + 1]
        .as_any()
        .downcast_ref::<IfFrameLoadedActionItem>()
    else {
        return false;
    };
    let Some(branch) = list[i + 2].as_any().downcast_ref::<IfItem>() else {
        return false;
    };
    let mut condition: &dyn GraphTargetItem = branch.expression.as_ref();
    while let Some(not) = condition.as_any().downcast_ref::<NotItem>()
        && not
            .get_original()
            .is_some_and(|inner| inner.as_any().downcast_ref::<NotItem>().is_some())
    {
        let Some(inner) = not.get_original() else {
            break;
        };
        condition = inner;
    }
    let body = loaded.get_actions();
    if body.len() != 2 {
        return false;
    }
    let store_ok = loaded
        .base()
        .src
        .as_ref()
        .is_some_and(|src| store_size_of(src.as_ref()) == Some(2));
    if !store_ok {
        return false;
    }
    let Some(first_pop) = body[0].as_any().downcast_ref::<PopItem>() else {
        return false;
    };
    if first_pop.resolved_value.is_some() {
        return false;
    }
    let second_value: &dyn GraphTargetItem = match body[1].as_any().downcast_ref::<PushItem>() {
        Some(push_item) => push_item.value().unwrap_or(body[1].as_ref()),
        None => body[1].as_ref(),
    };
    if !has_frame_loaded_boolean_value(state.source.version, second_value, true) {
        return false;
    }
    let Some(condition_pop) = condition.as_any().downcast_ref::<PopItem>() else {
        return false;
    };
    condition_pop.resolved_value.is_none()
}

fn store_size_of(item: &dyn crate::graph::graph_source_item::GraphSourceItem) -> Option<i32> {
    let any = item.source_as_any();
    if let Some(wait) = any.downcast_ref::<crate::flash::action::swf3::ActionWaitForFrame>() {
        return Some(wait.get_store_size());
    }
    if let Some(wait2) = any.downcast_ref::<super::super::swf4::wait::ActionWaitForFrame2>() {
        return Some(wait2.get_store_size());
    }
    None
}

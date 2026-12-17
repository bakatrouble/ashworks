// SPDX-License-Identifier: LGPL-3.0-or-later
//! Short-circuit condition handling for
//! `ActionGraph` (split from `hooks` for the layout
//! gate): `getShortCircuitRightSide` and
//! `prepareShortCircuitCondition` overrides.

use crate::graph::block::is_block_item;
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::goto_item::GotoItem;
use crate::graph::model::has_temp_index::temp_index_of;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::not_item::NotItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::translate_stack::TranslateStack;

use super::super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::super::model::action_item::is_valid_name;
use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::model::enumerate_action_item::EnumerateActionItem;
use super::super::model::enumerated_value_action_item::EnumeratedValueActionItem;
use super::super::model::set_member_action_item::SetMemberActionItem;
use super::super::model::set_variable_action_item::SetVariableActionItem;
use super::super::model::store_register_action_item::StoreRegisterActionItem;
use super::super::model::string_items::SetTargetActionItem;
use super::super::model::unload_items::SetTarget2ActionItem;
use super::super::swf4::push::PushValue;
use super::ActionGraph;

pub(super) fn get_short_circuit_right_side_impl(
    state: &ActionGraph,
    graph: &Graph,
    commands: &[Box<dyn GraphTargetItem>],
) -> Option<Box<dyn GraphTargetItem>> {
    let _ = state;
    if commands.len() == 3
        && commands[0].as_any().downcast_ref::<PopItem>().is_some()
        && (commands[1]
            .as_any()
            .downcast_ref::<SetVariableActionItem>()
            .is_some()
            || commands[1]
                .as_any()
                .downcast_ref::<SetMemberActionItem>()
                .is_some())
        && commands[2].as_any().downcast_ref::<PushItem>().is_some()
    {
        let Some(assignment_value) =
            super::super::model::set_type_action_item::set_type_get_value(commands[1].as_ref())
        else {
            return graph.base_get_short_circuit_right_side(commands);
        };
        let result = commands[2]
            .as_any()
            .downcast_ref::<PushItem>()
            .and_then(|push| push.value())
            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
        if super::super::model::set_type_action_item::set_type_compound_operator(
            commands[1].as_ref(),
        )
        .is_none()
            && let Some(store) = assignment_value
                .as_any()
                .downcast_ref::<StoreRegisterActionItem>()
            && let Some(result_item) = &result
            && let Some(dv) = result_item.as_any().downcast_ref::<DirectValueActionItem>()
            && let PushValue::Register(reg) = &dv.value
            && !store.define
            && store.register.number == reg.number
        {
            if let Some(variable) = commands[1].as_any().downcast_ref::<SetVariableActionItem>() {
                let name_ok = variable
                    .name
                    .as_any()
                    .downcast_ref::<DirectValueActionItem>()
                    .is_some_and(|name_dv| {
                        name_dv.is_string()
                            && is_valid_name(
                                &name_dv.to_string_no_quotes(&LocalData::empty()),
                                &["this", "super"],
                            )
                    });
                if !name_ok {
                    return Some(Box::new(CommaExpressionItem::new(
                        graph.dialect.clone(),
                        None,
                        result_item.base().line_start_item.clone(),
                        vec![commands[1].clone_box(), result_item.clone_box()],
                    )));
                }
            }
            if store.register.name.is_none()
                && store.get_src().is_some_and(|src| {
                    state.get_register_usage().is_some_and(|usage| {
                        usage.get_reads(src.as_ref()).is_some_and(|reads| {
                            reads.len() == 1
                                && result_item.get_src().is_some_and(|result_src| {
                                    result_src.get_address() == reads[0].item.get_address()
                                })
                                && reads[0].pos == result_item.get_pos()
                        })
                    })
                })
            {
                if let Some(variable) = commands[1].as_any().downcast_ref::<SetVariableActionItem>()
                {
                    let mut replacement = SetVariableActionItem::new(
                        commands[1].base().src.clone(),
                        commands[1].base().line_start_item.clone(),
                        variable.name.clone_box(),
                        store.value().clone_box(),
                    );
                    replacement.force_use_set = variable.force_use_set;
                    return Some(Box::new(replacement));
                }
                if let Some(member) = commands[1].as_any().downcast_ref::<SetMemberActionItem>() {
                    let mut replacement = SetMemberActionItem::new(
                        commands[1].base().src.clone(),
                        commands[1].base().line_start_item.clone(),
                        member.object.clone_box(),
                        member.object_name.clone_box(),
                        store.value().clone_box(),
                    );
                    replacement.is_setter = member.is_setter;
                    return Some(Box::new(replacement));
                }
            }
            return Some(commands[1].clone_box());
        }
    }
    graph.base_get_short_circuit_right_side(commands)
}

pub(super) fn prepare_short_circuit_condition_impl(
    state: &ActionGraph,
    graph: &Graph,
    condition: Box<dyn GraphTargetItem>,
    output: &mut Vec<Box<dyn GraphTargetItem>>,
    stack: &mut TranslateStack,
) -> Box<dyn GraphTargetItem> {
    let _ = graph;
    let _ = state;
    let size = output.len();
    if state.source.version > 4 || !stack.is_empty() || size < 3 {
        return condition;
    }
    let mut push_index = size - 1;
    while push_index > 0 && is_legacy_comma_command(output[push_index].as_ref()) {
        push_index -= 1;
    }
    if push_index == 0 && is_legacy_comma_command(output[0].as_ref()) {
        return condition;
    }
    let command_count = size - push_index - 1;
    if command_count == 0 {
        return condition;
    }
    let first_start = push_index.checked_sub(command_count);
    let Some(first_start) = first_start else {
        return condition;
    };
    if output[push_index]
        .as_any()
        .downcast_ref::<PushItem>()
        .is_none()
    {
        return condition;
    }
    let saved = output[push_index]
        .as_any()
        .downcast_ref::<PushItem>()
        .and_then(|push| push.value())
        .map(crate::graph::graph_target_item::GraphTargetItem::clone_box);
    let Some(saved) = saved else {
        return condition;
    };
    if saved.has_side_effect()
        || condition.has_side_effect()
        || temp_index_of(saved.as_ref()).is_some()
        || temp_index_of(condition.as_ref()).is_some()
    {
        return condition;
    }
    for i in 0..command_count {
        let first = &output[first_start + i];
        if !is_legacy_comma_command(first.as_ref())
            || !first.value_equals(output[push_index + 1 + i].as_ref())
        {
            return condition;
        }
    }
    let inverted = condition.invert(None).value_equals(saved.as_ref());
    if !inverted && !condition.value_equals(saved.as_ref()) {
        return condition;
    }
    let mut commands: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    for i in first_start..push_index {
        let item = &output[i];
        if let Some(dv) = item.as_any().downcast_ref::<DirectValueActionItem>()
            && dv.is_compile_time()
            && !dv.is_variable_computed()
        {
            continue;
        }
        if i > first_start
                && let Some(gv) = item.as_any().downcast_ref::<super::super::model::get_variable_action_item::GetVariableActionItem>()
                && let Some(sv) = output[i - 1].as_any().downcast_ref::<SetVariableActionItem>()
                && gv.name.value_equals(sv.name.as_ref())
            {
                continue;
            }
        commands.push(item.clone_box());
    }
    commands.push(saved.clone_box());
    let first = output[first_start].clone_box();
    let left: Box<dyn GraphTargetItem> = Box::new(CommaExpressionItem::new(
        Some(ActionGraphTargetDialect::instance()),
        first.base().src.clone(),
        first.base().line_start_item.clone(),
        commands,
    ));
    output.truncate(first_start);
    stack.push(left.clone_box());
    if inverted {
        Box::new(NotItem::new(
            Some(ActionGraphTargetDialect::instance()),
            condition.base().src.clone(),
            condition.base().line_start_item.clone(),
            left,
        ))
    } else {
        left
    }
}

/// Legacy comma-command validity (Java
/// `isLegacyCommaCommand` visitor).
fn is_legacy_comma_command(command: &dyn GraphTargetItem) -> bool {
    fn walk(item: &dyn GraphTargetItem, seen: &mut Vec<usize>) -> bool {
        let addr = std::ptr::from_ref(item).cast::<()>() as usize;
        if seen.contains(&addr) {
            return false;
        }
        seen.push(addr);
        let any = item.as_any();
        if is_block_item(item)
            || is_exit_item(item)
            || any.downcast_ref::<BreakItem>().is_some()
            || any.downcast_ref::<ContinueItem>().is_some()
            || any.downcast_ref::<LabelItem>().is_some()
            || any.downcast_ref::<GotoItem>().is_some()
            || any.downcast_ref::<PushItem>().is_some()
            || any.downcast_ref::<PopItem>().is_some()
            || temp_index_of(item).is_some()
            || any.downcast_ref::<EnumerateActionItem>().is_some()
            || any.downcast_ref::<EnumeratedValueActionItem>().is_some()
            || any.downcast_ref::<SetTargetActionItem>().is_some()
            || any.downcast_ref::<SetTarget2ActionItem>().is_some()
        {
            return false;
        }
        for child in item.get_all_sub_items() {
            if !walk(child.as_ref(), seen) {
                return false;
            }
        }
        true
    }
    walk(command, &mut Vec::new())
}

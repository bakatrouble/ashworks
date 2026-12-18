// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.prepareSecondPass` +
//! `checkSecondPassSwitches` (Java): collects
//! strict-equals switch chains from the first-pass
//! tree (with the DoWhile→UniversalLoop rewrite for
//! detection) into `ActionSecondPassData`.
//!
//! Documented deviations: the DoWhile rewrite runs
//! over clones for detection (the first-pass result
//! list itself is not mutated, unlike Java);
//! `switchBreaks` entries are recorded only when a
//! most-common part resolves (Java may store null);
//! missing decision parts skip the chain (Java
//! would deref null).

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::block::{block_subs_ref, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::LoopRef;
use crate::graph::model::dowhile_item::DoWhileItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::label_item::LabelItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::graph::second_pass_data::SecondPassData;
use crate::graph::throw_state::ThrowState;

use super::super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::super::action_second_pass::ActionSecondPassData;
use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::model::operations::{StrictEqActionItem, StrictNeqActionItem};
use super::super::swf4::push::PushValue;
use super::ActionGraph;

/// Java `prepareSecondPass`.
#[allow(
    clippy::unnecessary_wraps,
    reason = "Java prepareSecondPass may return null; hook shape is Option"
)]
pub(super) fn prepare_second_pass_impl(
    state: &ActionGraph,
    graph: &mut Graph,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    list: &[Box<dyn GraphTargetItem>],
) -> Option<SecondPassData> {
    let mut data = ActionSecondPassData::new();
    let mut processed: Vec<GraphPartRef> = Vec::new();
    check_second_pass_switches(
        graph,
        local_data,
        loops,
        throw_states,
        list,
        &mut data,
        &mut processed,
    );
    state.stash_prepared_second_pass(data.clone_payload());
    Some(data.base)
}

fn get_first_list_item(list: &[Box<dyn GraphTargetItem>]) -> Option<Box<dyn GraphTargetItem>> {
    for item in list {
        if item.as_any().downcast_ref::<LabelItem>().is_some() {
            continue;
        }
        return Some(item.clone_box());
    }
    None
}

fn check_second_pass_switches(
    graph: &mut Graph,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    list: &[Box<dyn GraphTargetItem>],
    data: &mut ActionSecondPassData,
    processed_ifs: &mut Vec<GraphPartRef>,
) {
    // Detection clone with DoWhile rewrites (Java
    // mutates the live list; see module doc).
    let mut detection: Vec<Box<dyn GraphTargetItem>> =
        list.iter().map(|item| item.clone_box()).collect();
    for index in 0..detection.len() {
        let is_do_while = detection[index]
            .as_any()
            .downcast_ref::<DoWhileItem>()
            .is_some();
        if !is_do_while {
            continue;
        }
        let mut dw = detection.remove(index);
        let Some(dw_item) = dw.as_any_mut().downcast_mut::<DoWhileItem>() else {
            detection.insert(index, dw);
            continue;
        };
        let loop_ref = dw_item.loop_ref().clone();
        let mut commands = dw_item.commands.take().unwrap_or_default();
        let mut expression = dw_item.expression.take().unwrap_or_default();
        let Some(expr) = expression.pop() else {
            detection.insert(index, dw);
            continue;
        };
        commands.extend(expression);
        let dialect = Some(ActionGraphTargetDialect::instance());
        let inverted = expr.invert(expr.base().src.clone());
        let break_item = crate::graph::model::break_item::BreakItem::new(
            dialect.clone(),
            None,
            None,
            loop_ref.borrow().id,
        );
        let mut if_item = IfItem::new(
            dialect.clone(),
            None,
            None,
            inverted,
            vec![Box::new(break_item)],
            Vec::new(),
        );
        if_item.decision_part = Some(crate::graph::graph_part::GraphPart::new(
            i32::MAX,
            i32::try_from(processed_ifs.len()).unwrap_or(i32::MAX),
        ));
        commands.push(Box::new(if_item));
        let universal = UniversalLoopItem::new(dialect, None, None, loop_ref, Some(commands));
        detection.insert(index, Box::new(universal));
    }
    check_switches_in_list(
        graph,
        local_data,
        loops,
        throw_states,
        &detection,
        data,
        processed_ifs,
    );
}

fn check_switches_in_list(
    graph: &mut Graph,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    list: &[Box<dyn GraphTargetItem>],
    data: &mut ActionSecondPassData,
    processed_ifs: &mut Vec<GraphPartRef>,
) {
    for item in list {
        if let Some(if_item) = item.as_any().downcast_ref::<IfItem>() {
            check_if_switch_chain(
                graph,
                local_data,
                loops,
                throw_states,
                if_item,
                data,
                processed_ifs,
            );
        }
        if is_block_item(item.as_ref())
            && let Some(subs) = block_subs_ref(item.as_ref())
        {
            for sub in subs {
                check_switches_in_list(
                    graph,
                    local_data,
                    loops,
                    throw_states,
                    sub,
                    data,
                    processed_ifs,
                );
            }
        }
    }
}

fn is_strict_switch_expr(item: &dyn GraphTargetItem) -> Option<bool> {
    // Some(is_neq)
    if item
        .as_any()
        .downcast_ref::<StrictNeqActionItem>()
        .is_some()
    {
        Some(true)
    } else if item.as_any().downcast_ref::<StrictEqActionItem>().is_some() {
        Some(false)
    } else {
        None
    }
}

fn strict_sides(
    item: &dyn GraphTargetItem,
) -> Option<(Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>)> {
    if let Some(eq) = item.as_any().downcast_ref::<StrictEqActionItem>() {
        let base = eq.binary_base();
        return Some((base.left_side.clone_box(), base.right_side.clone_box()));
    }
    if let Some(neq) = item.as_any().downcast_ref::<StrictNeqActionItem>() {
        let base = neq.binary_base();
        return Some((base.left_side.clone_box(), base.right_side.clone_box()));
    }
    None
}

fn check_if_switch_chain(
    graph: &mut Graph,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    if_item: &IfItem,
    data: &mut ActionSecondPassData,
    processed_ifs: &mut Vec<GraphPartRef>,
) {
    let Some(first_decision) = if_item.decision_part.clone() else {
        return;
    };
    if processed_ifs
        .iter()
        .any(|processed| part_eq(processed, &first_decision))
    {
        return;
    }
    let Some(mut is_neq) = is_strict_switch_expr(if_item.expression.as_ref()) else {
        return;
    };
    let Some((first_left, first_right)) = strict_sides(if_item.expression.as_ref()) else {
        return;
    };
    let (reg_id, svar): (i32, Option<Box<dyn GraphTargetItem>>) = if let Some(store) = first_left
        .as_any()
        .downcast_ref::<super::super::model::store_register_action_item::StoreRegisterActionItem>()
    {
        (store.register.number, None)
    } else {
        (-1, Some(first_left.clone_box()))
    };
    let mut switch_parts: Vec<GraphPartRef> = vec![first_decision.clone()];
    let mut switch_expressions: Vec<Box<dyn GraphTargetItem>> = vec![first_right];
    let mut switch_on_false: Vec<Option<GraphPartRef>> = vec![if_item.on_true_part.clone()];
    let mut switch_cases: Vec<Option<GraphPartRef>> = vec![if is_neq {
        if_item.on_true_part.clone()
    } else {
        if_item.on_false_part.clone()
    }];
    let mut current_item: Box<dyn GraphTargetItem> = Box::new(if_item.clone());
    while let Some(current_if) = current_item.as_any().downcast_ref::<IfItem>().cloned() {
        let branch_list: &[Box<dyn GraphTargetItem>] = if is_neq {
            &current_if.on_true
        } else {
            &current_if.on_false
        };
        let Some(first) = get_first_list_item(branch_list) else {
            break;
        };
        let Some(next_if) = first.as_any().downcast_ref::<IfItem>() else {
            break;
        };
        let Some(next_is_neq) = is_strict_switch_expr(next_if.expression.as_ref()) else {
            break;
        };
        let Some((left, right)) = strict_sides(next_if.expression.as_ref()) else {
            break;
        };
        is_neq = next_is_neq;
        let matched = if let Some(dv) = left.as_any().downcast_ref::<DirectValueActionItem>()
            && let PushValue::Register(reg) = &dv.value
        {
            reg.number == reg_id
        } else if let Some(svar_box) = &svar {
            left.value_equals(svar_box.as_ref())
        } else {
            false
        };
        if !matched {
            break;
        }
        if let Some(decision) = &current_if.decision_part {
            processed_ifs.push(decision.clone());
        }
        if let Some(next_decision) = &next_if.decision_part {
            processed_ifs.push(next_decision.clone());
            switch_parts.push(next_decision.clone());
        }
        switch_on_false.push(next_if.on_true_part.clone());
        switch_expressions.push(right);
        switch_cases.push(if is_neq {
            next_if.on_true_part.clone()
        } else {
            next_if.on_false_part.clone()
        });
        current_item = Box::new(next_if.clone());
    }
    if switch_parts.len() > 1 {
        let cases_present: Vec<GraphPartRef> = switch_cases.iter().flatten().cloned().collect();
        data.switch_parts.push(switch_parts);
        data.switch_on_false_parts
            .push(switch_on_false.into_iter().flatten().collect());
        data.switch_case_expressions.push(switch_expressions);
        data.base.switch_cases.push(cases_present.clone());
        if let Some(common) =
            graph.get_most_common_part(local_data, &cases_present, loops, throw_states, &[])
        {
            data.base.switch_breaks.push(common);
        }
    }
}

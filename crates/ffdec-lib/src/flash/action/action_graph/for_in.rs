// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ActionGraph.structureForInLoops` and
//! `structureCopiedEnumerationKey` (Java): recognize
//! enumerate-driven while/if shapes and fold them
//! into `ForInActionItem`s.
//!
//! Documented deviations: register-usage read
//! sites compare by action address + position
//! (Java identity over live actions; see the
//! `action_register_usage` module doc). Detections
//! read through clones; restructuring moves the
//! owned items out of the list.

use crate::flash::final_process_local_data::FinalProcessLocalData;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::loop_::Loop;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::model::true_item::TrueItem;
use crate::graph::model::while_item::WhileItem;

use super::super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::super::model::clauses::for_in_action_item::ForInActionItem;
use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::model::enumerate_action_item::EnumerateActionItem;
use super::super::model::enumerated_value_action_item::EnumeratedValueActionItem;
use super::super::model::operations::{EqActionItem, NeqActionItem};
use super::super::model::store_register_action_item::StoreRegisterActionItem;
use super::super::swf4::push::PushValue;
use super::ActionGraph;

type ItemList = Vec<Box<dyn GraphTargetItem>>;

/// Java `structureForInLoops`.
pub(super) fn structure_for_in_loops(
    state: &ActionGraph,
    list: &mut ItemList,
    local_data: &mut FinalProcessLocalData,
) {
    let mut t: i64 = 1;
    while t < i64::try_from(list.len()).unwrap_or(i64::MAX) {
        let index = usize::try_from(t).unwrap_or(usize::MAX);
        if super::copied_key::structure_copied_enumeration_key(state, list, index) {
            continue;
        }
        if let Some(next) = restructure_for_in_at(list, index, local_data) {
            t = i64::try_from(next).unwrap_or(i64::MAX);
            continue;
        }
        t += 1;
    }
}

pub(super) fn null_direct_value() -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Null))
}

pub(super) fn is_null_value(item: &dyn GraphTargetItem) -> bool {
    item.as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|dv| matches!(dv.value, PushValue::Null))
}

pub(super) fn is_register_value(item: &dyn GraphTargetItem, register: i32) -> bool {
    item.as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some_and(|dv| matches!(&dv.value, PushValue::Register(reg) if reg.number == register))
}

pub(super) fn comparison_sides(
    expression: &dyn GraphTargetItem,
) -> Option<(Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>)> {
    if let Some(eq) = expression.as_any().downcast_ref::<EqActionItem>() {
        let base = eq.binary_base();
        return Some((base.left_side.clone_box(), base.right_side.clone_box()));
    }
    if let Some(neq) = expression.as_any().downcast_ref::<NeqActionItem>() {
        let base = neq.binary_base();
        return Some((base.left_side.clone_box(), base.right_side.clone_box()));
    }
    None
}

fn body_of(item: &dyn GraphTargetItem) -> Option<&[Box<dyn GraphTargetItem>]> {
    if let Some(while_item) = item.as_any().downcast_ref::<WhileItem>() {
        return while_item.commands.as_deref();
    }
    if let Some(if_item) = item.as_any().downcast_ref::<IfItem>() {
        return Some(&if_item.on_true);
    }
    None
}

pub(super) fn enumerate_object_at(
    list: &ItemList,
    index: usize,
) -> Option<Box<dyn GraphTargetItem>> {
    if index == 0 {
        return None;
    }
    list[index - 1]
        .as_any()
        .downcast_ref::<EnumerateActionItem>()
        .map(|enumerate| enumerate.object.clone_box())
}

/// Detection result for one list position (Java
/// locals in `structureForInLoops`).
struct Detection {
    comparison_left: Box<dyn GraphTargetItem>,
    comparison_right: Box<dyn GraphTargetItem>,
    enumerate_object: Box<dyn GraphTargetItem>,
    loop_ref: Option<crate::graph::loop_::LoopRef>,
    inner_if_removed: bool,
}

fn detect_for_in(list: &ItemList, index: usize) -> Option<Detection> {
    let body = body_of(list[index].as_ref())?;
    let mut loop_ref: Option<crate::graph::loop_::LoopRef> = None;
    let checked_condition: Box<dyn GraphTargetItem>;
    let mut inner_if_removed = false;
    if let Some(while_item) = list[index].as_any().downcast_ref::<WhileItem>() {
        let expression = while_item.expression.as_ref()?;
        checked_condition = expression.last()?.clone_box();
        loop_ref = Some(while_item.loop_ref().clone());
    } else {
        let if_item = list[index].as_any().downcast_ref::<IfItem>()?;
        if !if_item.on_false.is_empty() {
            return None;
        }
        checked_condition = if_item.expression.clone_box();
    }
    #[allow(
        clippy::type_complexity,
        reason = "(left, right, from_switch) detection tuple as in Java locals"
    )]
    let mut comparison: Option<(Box<dyn GraphTargetItem>, Box<dyn GraphTargetItem>, bool)> = None;
    // Switch-shaped Eq detection (Java first block).
    if checked_condition
        .as_any()
        .downcast_ref::<TrueItem>()
        .is_some()
        && !body.is_empty()
        && let Some(inner_if) = body[0].as_any().downcast_ref::<IfItem>()
        && inner_if.on_false.is_empty()
        && !inner_if.on_true.is_empty()
        && inner_if
            .on_true
            .last()
            .is_some_and(|last| last.as_any().downcast_ref::<BreakItem>().is_some())
    {
        let inner_condition = inner_if.expression.clone_box();
        if let Some((left, right)) = comparison_sides(inner_condition.as_ref())
            && inner_condition
                .as_any()
                .downcast_ref::<EqActionItem>()
                .is_some()
            && is_null_value(right.as_ref())
            && let Some(_object) = enumerate_object_at(list, index)
            && left
                .as_any()
                .downcast_ref::<StoreRegisterActionItem>()
                .is_some()
        {
            inner_if_removed = true;
            comparison = Some((left, right, true));
        }
    }
    if comparison.is_none()
        && checked_condition
            .as_any()
            .downcast_ref::<NeqActionItem>()
            .is_some()
        && let Some((left, right)) = comparison_sides(checked_condition.as_ref())
        && is_null_value(right.as_ref())
        && let Some(_object) = enumerate_object_at(list, index)
        && left
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
            .is_some()
    {
        comparison = Some((left, right, false));
    }
    let (left, right, _from_switch) = comparison?;
    let object = enumerate_object_at(list, index)?;
    Some(Detection {
        comparison_left: left,
        comparison_right: right,
        enumerate_object: object,
        loop_ref,
        inner_if_removed,
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "Java structureForInLoops restructure ported as written"
)]
fn restructure_for_in_at(
    list: &mut ItemList,
    index: usize,
    local_data: &mut FinalProcessLocalData,
) -> Option<usize> {
    let mut detection = detect_for_in(list, index)?;
    // Branch 1: set-type first body item (Java).
    let first_branch_value_register = body_of(list[index].as_ref())
        .and_then(|body| body.first())
        .and_then(|first| {
            let value =
                super::super::model::set_type_action_item::set_type_get_value(first.as_ref())?;
            let dv = value.as_any().downcast_ref::<DirectValueActionItem>()?;
            if let PushValue::Register(reg) = &dv.value {
                Some(reg.number)
            } else {
                None
            }
        });
    let left_store_register = detection.comparison_left_with_store_register();
    if let (Some(reg_number), Some(store_number)) =
        (first_branch_value_register, left_store_register)
        && reg_number == store_number
        && is_null_value(detection.comparison_right.as_ref())
        && detection.comparison_left_value_is_enumerated()
    {
        let mut item_box = list.remove(index);
        let mut body = take_body(&mut item_box);
        if detection.inner_if_removed && !body.is_empty() {
            body.remove(0);
        }
        let loop_ref = if let Some(existing) = detection.loop_ref.take() {
            existing
        } else {
            let created = Loop::new(
                i64::try_from(local_data.loops.len()).unwrap_or(i64::MAX),
                None,
                None,
            );
            body.push(Box::new(BreakItem::new(
                Some(ActionGraphTargetDialect::instance()),
                None,
                None,
                created.borrow().id,
            )));
            created
        };
        let mut sti = body.remove(0);
        super::super::model::set_type_action_item::set_type_set_value(
            sti.as_mut(),
            null_direct_value(),
        );
        let object = detection.enumerate_object.clone_box();
        list.insert(
            index,
            Box::new(ForInActionItem::new(
                None, None, loop_ref, sti, object, body,
            )),
        );
        list.remove(index - 1);
        // TemporaryItem cleanup (Java trailing block):
        // comparison left's stored value is a TemporaryItem
        // matching the preceding SetTemporaryItem.
        let temp_index = detection
            .comparison_left
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
            .and_then(|store| store.value().as_any().downcast_ref::<TemporaryItem>())
            .map(|ti| ti.temp_index);
        let mut forin_index = index - 1;
        if let Some(temp_index) = temp_index
            && index >= 2
            && let Some(st) = list[index - 2].as_any().downcast_ref::<SetTemporaryItem>()
            && st.temp_index == temp_index
        {
            list.remove(index - 2);
            forin_index -= 1;
        }
        return Some(forin_index + 1);
    }
    // Branch 2 (Java generic): checkedBody aliased.
    let mut item_box = list.remove(index);
    let mut body = take_body(&mut item_box);
    if detection.inner_if_removed && !body.is_empty() {
        body.remove(0);
    }
    let loop_ref = if let Some(existing) = detection.loop_ref.take() {
        existing
    } else {
        let created = Loop::new(
            i64::try_from(local_data.loops.len()).unwrap_or(i64::MAX),
            None,
            None,
        );
        body.push(Box::new(BreakItem::new(
            Some(ActionGraphTargetDialect::instance()),
            None,
            None,
            created.borrow().id,
        )));
        created
    };
    list.remove(index - 1);
    let mut insert_at = index - 1;
    let mut object = detection.enumerate_object.clone_box();
    if let Some(set_object) =
        super::super::model::set_type_action_item::set_type_get_object(object.as_ref())
    {
        list.insert(insert_at, object.clone_box());
        insert_at += 1;
        object = set_object;
    }
    list.insert(
        insert_at,
        Box::new(ForInActionItem::new(
            None,
            None,
            loop_ref,
            detection.comparison_left.clone_box(),
            object,
            body,
        )),
    );
    if insert_at + 1 < list.len()
        && list[insert_at + 1]
            .as_any()
            .downcast_ref::<EnumeratedValueActionItem>()
            .is_some()
    {
        list.remove(insert_at + 1);
    }
    Some(insert_at + 1)
}

impl Detection {
    fn comparison_left_with_store_register(&self) -> Option<i32> {
        self.comparison_left
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
            .map(|store| store.register.number)
    }

    fn comparison_left_value_is_enumerated(&self) -> bool {
        let Some(store) = self
            .comparison_left
            .as_any()
            .downcast_ref::<StoreRegisterActionItem>()
        else {
            return false;
        };
        let through = store.value().get_through_duplicate();
        through
            .as_any()
            .downcast_ref::<EnumeratedValueActionItem>()
            .is_some()
    }
}

fn take_body(item_box: &mut Box<dyn GraphTargetItem>) -> Vec<Box<dyn GraphTargetItem>> {
    if let Some(while_item) = item_box.as_any_mut().downcast_mut::<WhileItem>() {
        return while_item.commands.take().unwrap_or_default();
    }
    if let Some(if_item) = item_box.as_any_mut().downcast_mut::<IfItem>() {
        return std::mem::take(&mut if_item.on_true);
    }
    Vec::new()
}

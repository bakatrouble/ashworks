// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tell-target restructuring scans (split from
//! `final_process` for the layout gate).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;

use super::super::model::clauses::tell_target_action_item::TellTargetActionItem;
use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::model::function_action_item::FunctionActionItem;
use super::super::model::get_property_action_item::GetPropertyActionItem;
use super::super::model::string_items::SetTargetActionItem;
use super::super::model::unload_items::SetTarget2ActionItem;
use super::super::swf4::push::PushValue;
use crate::flash::EcmaValue;

type ItemList = Vec<Box<dyn GraphTargetItem>>;

/// Both tell-target restructurings (Java finalProcess
/// first do-while loop and the empty-telltarget pass).
pub(super) fn tell_target_pass(list: &mut ItemList) {
    // First loop: repeats until a pair is wrapped.
    loop {
        let wrapped = tell_target_scan_first(list);
        if !wrapped {
            break;
        }
    }
    // Second pass: empty telltargets.
    tell_target_scan_second(list);
}

#[allow(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "Java telltarget scan ported as written"
)]
fn tell_target_scan_first(list: &mut ItemList) -> bool {
    let mut target_start: Option<usize> = None;
    let mut target_end: Option<usize> = None;
    let mut target: Option<Box<dyn GraphTargetItem>> = None;
    let mut target_start_item: Option<Box<dyn GraphTargetItem>> = None;
    let mut t = 0usize;
    while t < list.len() {
        // Index-based scan (Java mutates during scan).
        let mut remove_current = false;
        let mut break_scan = false;
        {
            let item = &list[t];
            if let Some(push) = item.as_any().downcast_ref::<PushItem>() {
                let push_value = push.value();
                let is_target_property = push_value.is_some_and(|value| {
                    value
                        .as_any()
                        .downcast_ref::<GetPropertyActionItem>()
                        .is_some_and(|gp| gp.property_index == 11)
                });
                if is_target_property {
                    remove_current = true;
                } else if push_value.is_some_and(|value| {
                    value
                        .as_any()
                        .downcast_ref::<FunctionActionItem>()
                        .is_some()
                }) {
                    // Java list.set(t, pi.value): unwrap the push.
                    if let Some(value) = push_value {
                        list[t] = value.clone_box();
                    }
                }
            }
            if !remove_current
                && let Some(st) = list[t].as_any().downcast_ref::<SetTemporaryItem>()
                && let Some(value) = st.value()
                && let Some(gp) = value.as_any().downcast_ref::<GetPropertyActionItem>()
                && gp.property_index == 11
            {
                remove_current = true;
            }
            if !remove_current {
                if let Some(st) = list[t].as_any().downcast_ref::<SetTargetActionItem>() {
                    if st.target.is_empty() {
                        if target_start.is_some() {
                            target_end = Some(t);
                            break_scan = true;
                        }
                    } else {
                        target = Some(Box::new(DirectValueActionItem::new_value(PushValue::Str(
                            st.target.clone(),
                        ))));
                        target_start = Some(t);
                        target_start_item = Some(list[t].clone_box());
                    }
                }
                if !break_scan
                    && let Some(st) = list[t].as_any().downcast_ref::<SetTarget2ActionItem>()
                {
                    if st.target.as_any().downcast_ref::<PopItem>().is_some()
                        || st.target.as_any().downcast_ref::<TemporaryItem>().is_some()
                    {
                        remove_current = true;
                    } else if is_empty_string_result(st.target.as_ref()) {
                        if target_start.is_some() {
                            target_end = Some(t);
                            break_scan = true;
                        }
                    } else {
                        target_start = Some(t);
                        target = Some(st.target.clone_box());
                        target_start_item = Some(list[t].clone_box());
                    }
                }
            }
        }
        if remove_current {
            list.remove(t);
            continue;
        }
        if break_scan {
            break;
        }
        t += 1;
    }
    if let (Some(_), None) = (target_start, target_end) {
        let mut end = list.len();
        if end > 0
            && list[end - 1]
                .as_any()
                .downcast_ref::<ScriptEndItem>()
                .is_some()
        {
            end -= 1;
        }
        target_end = Some(end);
    }
    if let (Some(start), Some(end), Some(target_item)) =
        (target_start, target_end, target_start_item)
    {
        let Some(target_value) = target else {
            return false;
        };
        let tell_items: ItemList = list[start + 1..end].iter().map(|i| i.clone_box()).collect();
        let mut new_list: ItemList = list[..start].iter().map(|i| i.clone_box()).collect();
        new_list.push(Box::new(TellTargetActionItem::new(
            target_item.base().src.clone(),
            target_item.base().line_start_item.clone(),
            target_value,
            tell_items,
        )));
        new_list.extend(list[end + 1..].iter().map(|i| i.clone_box()));
        *list = new_list;
        return true;
    }
    false
}

fn tell_target_scan_second(list: &mut ItemList) {
    let mut target_start: Option<usize> = None;
    let mut target_end: Option<usize> = None;
    let mut target: Option<Box<dyn GraphTargetItem>> = None;
    let mut target_start_item: Option<Box<dyn GraphTargetItem>> = None;
    let mut t = 0usize;
    while t < list.len() {
        let mut wrapped_now = false;
        {
            let item = &list[t];
            if let Some(st) = item.as_any().downcast_ref::<SetTargetActionItem>() {
                if st.target.is_empty() {
                    if target_start.is_some() {
                        target_end = Some(t);
                    } else {
                        target_start = Some(t);
                        target_start_item = Some(item.clone_box());
                        target = Some(Box::new(DirectValueActionItem::new_value(PushValue::Str(
                            st.target.clone(),
                        ))));
                    }
                } else if target_start.is_some() {
                    target_end = Some(t);
                }
            }
            if let Some(st) = item.as_any().downcast_ref::<SetTarget2ActionItem>() {
                if is_empty_string_result(st.target.as_ref()) {
                    if target_start.is_some() {
                        target_end = Some(t);
                    } else {
                        target_start = Some(t);
                        target_start_item = Some(item.clone_box());
                        target = Some(st.target.clone_box());
                    }
                } else if target_start.is_some() {
                    target_end = Some(t);
                }
            }
            if item
                .as_any()
                .downcast_ref::<TellTargetActionItem>()
                .is_some()
                && target_start.is_some()
            {
                target_end = Some(t);
            }
        }
        if let (Some(start), Some(end), Some(start_item), Some(target_value)) =
            (target_start, target_end, &target_start_item, &target)
        {
            let is_tell = list[t]
                .as_any()
                .downcast_ref::<TellTargetActionItem>()
                .is_some();
            let tell_items: ItemList = list[start + 1..end].iter().map(|i| i.clone_box()).collect();
            let mut new_list: ItemList = list[..start].iter().map(|i| i.clone_box()).collect();
            new_list.push(Box::new(TellTargetActionItem::new(
                start_item.base().src.clone(),
                start_item.base().line_start_item.clone(),
                target_value.clone_box(),
                tell_items,
            )));
            let suffix_from = if is_tell { end } else { end + 1 };
            new_list.extend(list[suffix_from..].iter().map(|i| i.clone_box()));
            *list = new_list;
            target_start = None;
            target_end = None;
            target = None;
            target_start_item = None;
            t = 0;
            wrapped_now = true;
        }
        if !wrapped_now {
            t += 1;
        }
    }
}

fn is_empty_string_result(item: &dyn GraphTargetItem) -> bool {
    item.get_result()
        .is_some_and(|result| result == EcmaValue::Str(String::new()))
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Typed-catch parsing for `ActionTry.translateContainer`
//! (split from `try_action` for the layout gate).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::pop_item::PopItem;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;

use super::super::model::cast_op_action_item::CastOpActionItem;
use super::super::model::define_local_action_item::DefineLocalActionItem;
use super::super::model::direct_value_action_item::DirectValueActionItem;
use super::super::model::temporary_register::TemporaryRegister;
use super::super::swf4::push::PushValue;

/// Takes one container part (Java `contents.get(i)`;
/// empty when absent, where Java would throw).
pub(super) fn take_part(
    content: &mut [Vec<Box<dyn GraphTargetItem>>],
    index: usize,
) -> Vec<Box<dyn GraphTargetItem>> {
    content.get_mut(index).map_or_else(Vec::new, std::mem::take)
}

fn clone_part(part: &[Box<dyn GraphTargetItem>]) -> Vec<Box<dyn GraphTargetItem>> {
    part.iter().map(|item| item.clone_box()).collect()
}

/// Register number of a cast operand (Java inline
/// DirectValue/RegisterNumber + TemporaryRegister arms).
fn cast_register_number(object: &dyn GraphTargetItem) -> Option<i32> {
    if let Some(dv) = object.as_any().downcast_ref::<DirectValueActionItem>() {
        if let PushValue::Register(reg) = &dv.value {
            return Some(reg.number);
        }
    } else if let Some(tr) = object.as_any().downcast_ref::<TemporaryRegister>() {
        return Some(tr.get_reg_id());
    }
    None
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "Java catch-typed parsing loop ported as written"
)]
pub(super) fn parse_catch_typed(
    mut body: Vec<Box<dyn GraphTargetItem>>,
    catch_register: i32,
    names: &mut Vec<Box<dyn GraphTargetItem>>,
    types: &mut Vec<Option<Box<dyn GraphTargetItem>>>,
    commands: &mut Vec<Vec<Box<dyn GraphTargetItem>>>,
) {
    if body.len() < 2 {
        return;
    }
    let mut pos: usize = 0;
    'loopex: while body
        .get(pos)
        .is_some_and(|item| item.as_any().downcast_ref::<SetTemporaryItem>().is_some())
    {
        let sti_temp = body[pos]
            .as_any()
            .downcast_ref::<SetTemporaryItem>()
            .map_or(-1, |sti| sti.temp_index);
        if pos + 1 >= body.len() {
            break;
        }
        let Some(dup_temp) = body[pos + 1]
            .as_any()
            .downcast_ref::<PushItem>()
            .and_then(|push| push.value())
            .and_then(|value| value.as_any().downcast_ref::<DuplicateSourceItem>())
            .map(|dup| dup.temp_index)
        else {
            break;
        };
        if dup_temp != sti_temp {
            break;
        }
        let Some(value_item) = body[pos]
            .as_any()
            .downcast_ref::<SetTemporaryItem>()
            .and_then(|sti| sti.value())
            .map(crate::graph::graph_target_item::GraphTargetItem::clone_box)
        else {
            break;
        };
        let Some(co) = value_item.as_any().downcast_ref::<CastOpActionItem>() else {
            break;
        };
        let Some(reg_number) = cast_register_number(co.object.as_ref()) else {
            break;
        };
        if reg_number != catch_register {
            break;
        }
        types.push(Some(co.constructor.clone_box()));
        if pos + 2 >= body.len() {
            break;
        }
        let Some(ifi) = body[pos + 2].as_any().downcast_ref::<IfItem>() else {
            break;
        };
        let on_true = clone_part(&ifi.on_true);
        let mut on_false = clone_part(&ifi.on_false);
        let mut on_false_pos: usize = 0;
        let on_true_terminal = on_true
            .last()
            .is_some_and(|last| last_is_terminal_control(last.as_ref()));
        if ifi.on_false.is_empty() && !on_true.is_empty() && on_true_terminal {
            on_false = clone_part(&body);
            on_false_pos = pos + 3;
        }
        if !on_true.is_empty()
            && let Some(dl) = on_true[0].as_any().downcast_ref::<DefineLocalActionItem>()
        {
            names.push(dl.name.clone_box());
            let mut catch_body = clone_part(&on_true);
            catch_body.remove(0);
            commands.push(catch_body);
            if on_false.len() <= on_false_pos {
                break 'loopex;
            }
            if on_false[on_false_pos]
                .as_any()
                .downcast_ref::<PopItem>()
                .is_none()
            {
                break 'loopex;
            }
            pos = on_false_pos + 1;
            body = on_false;
        } else if on_false.len() > on_false_pos
            && let Some(dl) = on_false[on_false_pos]
                .as_any()
                .downcast_ref::<DefineLocalActionItem>()
        {
            names.push(dl.name.clone_box());
            let mut catch_body = clone_part(&on_false[on_false_pos..]);
            catch_body.remove(0);
            commands.push(catch_body);
            if !on_true.is_empty() && on_true[0].as_any().downcast_ref::<PopItem>().is_some() {
                pos = 1;
                body = on_true;
            }
        } else {
            break;
        }
    }
    if let Some(dl) = body
        .get(pos)
        .and_then(|item| item.as_any().downcast_ref::<DefineLocalActionItem>())
    {
        names.push(dl.name.clone_box());
        types.push(None);
        let mut catch_body = clone_part(&body);
        if !catch_body.is_empty() {
            catch_body.remove(0);
        }
        if !catch_body.is_empty() {
            catch_body.remove(0);
        }
        commands.push(catch_body);
    }
}

/// Whether an item is terminal control (Java
/// ExitItem/BreakItem/ContinueItem last-item check).
fn last_is_terminal_control(last: &dyn GraphTargetItem) -> bool {
    let any = last.as_any();
    is_exit_item(last)
        || any.downcast_ref::<BreakItem>().is_some()
        || any.downcast_ref::<ContinueItem>().is_some()
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Member-path helpers and ternar expansion of
//! `ActionScript2ClassDetector` (Java `isMemberOfPath`,
//! `getMembersPath`, `setMemberToGetMember`,
//! `newToGetMember`, `getSetMembersPath`,
//! `getAsRegisterNum`, `getWithoutGlobal`, `getAsString`,
//! `expandTernars`).

use crate::flash::action::action_graph_target_dialect::ActionGraphTargetDialect;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::get_member_action_item::GetMemberActionItem;
use crate::flash::action::model::get_variable_action_item::GetVariableActionItem;
use crate::flash::action::model::new_method_action_item::NewMethodActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::action::model::set_member_action_item::SetMemberActionItem;
use crate::flash::action::model::set_variable_action_item::SetVariableActionItem;
use crate::flash::action::model::temporary_register::TemporaryRegister;
use crate::flash::action::swf4::push::PushValue;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::comma_expression_item::CommaExpressionItem;
use crate::graph::model::if_item::IfItem;
use crate::graph::model::ternar_op_item::TernarOpItem;

use super::{AssertException, DetectorResult};

/// Direct-value string of an item, if it is a string
/// literal (Java `DirectValueActionItem` + `isString` +
/// `getAsString` funnel used by the path helpers).
pub(super) fn direct_string(item: &dyn GraphTargetItem) -> Option<String> {
    let dv = item.as_any().downcast_ref::<DirectValueActionItem>()?;
    if dv.is_string() {
        dv.get_as_string()
    } else {
        None
    }
}

/// Checks whether an item is a direct submember of the
/// path; on success writes the new member name (Java
/// `isMemberOfPath` with `Reference<String>` out-param).
pub(crate) fn is_member_of_path(
    item: &dyn GraphTargetItem,
    object_path: &[String],
    new_path_item: &mut String,
) -> bool {
    let Some(path) = get_members_path(item) else {
        return false;
    };
    if path.len() != object_path.len() + 1 {
        return false;
    }
    for (i, segment) in object_path.iter().enumerate() {
        if path[i] != *segment {
            return false;
        }
    }
    if let Some(last) = path.last() {
        new_path_item.clone_from(last);
    }
    true
}

/// Path of variable + get-members: `a.b.c.d` =>
/// `[a, b, c, d]` (Java `getMembersPath`).
#[must_use]
pub fn get_members_path(item: &dyn GraphTargetItem) -> Option<Vec<String>> {
    let mut ret: Vec<String> = Vec::new();
    let mut current: &dyn GraphTargetItem = item;
    while let Some(mem) = current.as_any().downcast_ref::<GetMemberActionItem>() {
        let member_name = direct_string(mem.member_name.as_ref())?;
        ret.insert(0, member_name);
        current = mem.object.as_ref();
    }
    let var = current.as_any().downcast_ref::<GetVariableActionItem>()?;
    let var_name = direct_string(var.name.as_ref())?;
    ret.insert(0, var_name);
    Some(ret)
}

/// Converts `SetMember`/`SetVariable` to the matching
/// get item (Java `setMemberToGetMember`); `None` for
/// other types (Java returns null).
#[must_use]
pub fn set_member_to_get_member(item: &dyn GraphTargetItem) -> Option<Box<dyn GraphTargetItem>> {
    if let Some(sm) = item.as_any().downcast_ref::<SetMemberActionItem>() {
        return Some(Box::new(GetMemberActionItem::new(
            None,
            None,
            sm.object.clone_box(),
            sm.object_name.clone_box(),
        )));
    }
    if let Some(sv) = item.as_any().downcast_ref::<SetVariableActionItem>() {
        return Some(Box::new(GetVariableActionItem::new(
            None,
            None,
            sv.name.clone_box(),
        )));
    }
    None
}

/// Converts `NewMethod`/`NewObject` to the matching get
/// item (Java `newToGetMember`).
pub(crate) fn new_to_get_member(
    nobj: &dyn GraphTargetItem,
) -> DetectorResult<Box<dyn GraphTargetItem>> {
    if let Some(nm) = nobj.as_any().downcast_ref::<NewMethodActionItem>() {
        return Ok(Box::new(GetMemberActionItem::new(
            nobj.get_src(),
            nobj.get_line_start_item(),
            nm.script_object.clone_box(),
            nm.method_name.clone_box(),
        )));
    }
    if let Some(no) = nobj.as_any().downcast_ref::<NewObjectActionItem>() {
        return Ok(Box::new(GetVariableActionItem::new(
            nobj.get_src(),
            nobj.get_line_start_item(),
            no.object_name.clone_box(),
        )));
    }
    Err(AssertException::new("NewMethod or NewObject expected"))
}

/// Path of set-members: `a.b.c.d = v` => `[a, b, c, d]`
/// (Java `getSetMembersPath`).
#[must_use]
pub fn get_set_members_path(item: &dyn GraphTargetItem) -> Option<Vec<String>> {
    if let Some(sv) = item.as_any().downcast_ref::<SetVariableActionItem>() {
        let name = direct_string(sv.name.as_ref())?;
        return Some(vec![name]);
    }
    if let Some(sm) = item.as_any().downcast_ref::<SetMemberActionItem>() {
        let current_member_name = direct_string(sm.object_name.as_ref())?;
        let mut path = get_members_path(sm.object.as_ref())?;
        path.push(current_member_name);
        return Some(path);
    }
    None
}

/// Register id of a direct-value register or temporary
/// register item (Java `getAsRegisterNum`).
pub(crate) fn get_as_register_num(
    item: &dyn GraphTargetItem,
    assert_name: &str,
) -> DetectorResult<i32> {
    if let Some(dv) = item.as_any().downcast_ref::<DirectValueActionItem>()
        && let PushValue::Register(rn) = &dv.value
    {
        return Ok(rn.number);
    }
    if let Some(tr) = item.as_any().downcast_ref::<TemporaryRegister>() {
        return Ok(tr.get_reg_id());
    }
    Err(AssertException::new(&format!(
        "not a register - {assert_name}"
    )))
}

/// Gets the item without the `_global` prefix (Java
/// `getWithoutGlobal`); operates on an owned clone (see
/// the module doc).
#[must_use]
pub fn get_without_global(item: &dyn GraphTargetItem) -> Box<dyn GraphTargetItem> {
    let mut owned = item.clone_box();
    if owned
        .as_any()
        .downcast_ref::<GetMemberActionItem>()
        .is_none()
    {
        return owned;
    }
    // Single-member case: `_global.x` -> `x` (Java returns
    // the fresh GetVariable directly).
    let root_global_member_name = owned
        .as_any()
        .downcast_ref::<GetMemberActionItem>()
        .and_then(|root| {
            let object_is_global = root
                .object
                .as_any()
                .downcast_ref::<GetVariableActionItem>()
                .is_some_and(|v| {
                    v.name
                        .as_any()
                        .downcast_ref::<DirectValueActionItem>()
                        .is_some_and(|dv| matches!(&dv.value, PushValue::Str(s) if s == "_global"))
                });
            if object_is_global {
                Some(root.member_name.clone_box())
            } else {
                None
            }
        });
    if let Some(member_name) = root_global_member_name {
        return Box::new(GetVariableActionItem::new(None, None, member_name));
    }
    strip_global_in_chain(&mut *owned);
    owned
}

/// Replaces the innermost `_global` get-member of a chain
/// in place (Java `lastMember.object = gvt`): the member
/// whose object is the `_global` variable is replaced by a
/// plain variable of its member name.
fn strip_global_in_chain(item: &mut dyn GraphTargetItem) {
    let Some(gm) = item.as_any_mut().downcast_mut::<GetMemberActionItem>() else {
        return;
    };
    let inner_global_member_name = gm
        .object
        .as_any()
        .downcast_ref::<GetMemberActionItem>()
        .and_then(|inner| {
            let object_is_global = inner
                .object
                .as_any()
                .downcast_ref::<GetVariableActionItem>()
                .is_some_and(|v| {
                    v.name
                        .as_any()
                        .downcast_ref::<DirectValueActionItem>()
                        .is_some_and(|dv| matches!(&dv.value, PushValue::Str(s) if s == "_global"))
                });
            if object_is_global {
                Some(inner.member_name.clone_box())
            } else {
                None
            }
        });
    if let Some(member_name) = inner_global_member_name {
        gm.object = Box::new(GetVariableActionItem::new(None, None, member_name));
        return;
    }
    strip_global_in_chain(gm.object.as_mut());
}

/// String value of a direct-value item (Java
/// `getAsString(item, itemName)` with assert failures).
pub(crate) fn get_as_string(item: &dyn GraphTargetItem, item_name: &str) -> DetectorResult<String> {
    let Some(dv) = item.as_any().downcast_ref::<DirectValueActionItem>() else {
        return Err(AssertException::new(&format!(
            "{item_name} not DirectValue"
        )));
    };
    if !dv.is_string() {
        return Err(AssertException::new(&format!("{item_name} not string")));
    }
    Ok(dv.get_as_string().unwrap_or_default())
}

/// Expands ternars to ifs (Java `expandTernars`).
pub(crate) fn expand_ternars(commands: &mut [Box<dyn GraphTargetItem>]) {
    for slot in commands.iter_mut() {
        let Some(ter) = slot.as_any().downcast_ref::<TernarOpItem>().cloned() else {
            continue;
        };
        let on_true = branch_commands(ter.on_true.as_ref());
        let on_false = branch_commands(ter.on_false.as_ref());
        *slot = Box::new(IfItem::new(
            Some(ActionGraphTargetDialect::instance()),
            None,
            None,
            ter.expression,
            on_true,
            on_false,
        ));
    }
}

fn branch_commands(item: &dyn GraphTargetItem) -> Vec<Box<dyn GraphTargetItem>> {
    if let Some(ce) = item.as_any().downcast_ref::<CommaExpressionItem>() {
        ce.commands.iter().map(|c| c.clone_box()).collect()
    } else {
        vec![item.clone_box()]
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Runtime values and member dispatch for the
//! AS1/2 execute interpreter.
//!
//! Java passes raw `Object`s everywhere in the
//! execute model (`LocalDataArea` stack,
//! variables, `ActionScriptObject` members);
//! the port models them as `ScriptValue`
//! (`local_data_area` module): `EcmaValue`
//! primitives plus `Rc<RefCell<...>>` cells for
//! the object-model classes so Java identity
//! (`==`) ports as `Rc::ptr_eq`.
//!
//! Documented deviations: object→primitive
//! conversions use the `"[object Object]"`
//! stand-in (Java falls back to `Object.toString`
//! identity strings, which never parse as
//! numbers and never equal script literals);
//! `getMember` terminal misses return
//! `undefined` where Java returns `null`.

use crate::flash::EcmaValue;
use crate::flash::action::model::type_of_action_item::TypeOfActionItem;
use crate::flash::ecma::{to_boolean, to_number_as2};

use super::action_script_array::ActionScriptArray;
use super::local_data_area::ScriptValue;

/// Splits a member path (Java `setMember` /
/// `getMember` path handling: leading `/` splits
/// on `/`, otherwise on `.`; Java `String.split`
/// drops trailing empty segments).
#[must_use]
pub fn split_member_path(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = if let Some(rest) = path.strip_prefix('/') {
        rest.split('/').map(str::to_string).collect()
    } else {
        path.split('.').map(str::to_string).collect()
    };
    while parts.len() > 1 && parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    parts
}

/// Whole-path numeric array index (Java
/// `ActionScriptArray` `[1-9][0-9]*|0` regex;
/// overflowing literals fall through to member
/// lookup where Java would throw).
#[must_use]
pub fn parse_array_index(path: &str) -> Option<i32> {
    if path.is_empty() || !path.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if path.len() > 1 && path.starts_with('0') {
        return None;
    }
    path.parse::<i32>().ok()
}

/// Whether the value is an object-model value
/// (Java `instanceof ActionScriptObject`).
#[must_use]
pub fn value_is_object_like(value: &ScriptValue) -> bool {
    !matches!(value, ScriptValue::Ecma(_))
}

/// Identity comparison (Java `==` on objects).
#[must_use]
pub fn value_same_object(left: &ScriptValue, right: &ScriptValue) -> bool {
    match (left, right) {
        (ScriptValue::Object(a), ScriptValue::Object(b)) => std::rc::Rc::ptr_eq(a, b),
        (ScriptValue::Function(a), ScriptValue::Function(b)) => std::rc::Rc::ptr_eq(a, b),
        (ScriptValue::Array(a), ScriptValue::Array(b)) => std::rc::Rc::ptr_eq(a, b),
        (ScriptValue::Display(a), ScriptValue::Display(b)) => std::rc::Rc::ptr_eq(a, b),
        (ScriptValue::Stage(a), ScriptValue::Stage(b)) => std::rc::Rc::ptr_eq(a, b),
        (ScriptValue::DepthAdapter(a), ScriptValue::DepthAdapter(b)) => std::rc::Rc::ptr_eq(a, b),
        _ => false,
    }
}

/// Own members snapshot (Java `members` map
/// view; empty for primitives).
#[must_use]
pub fn value_own_members(value: &ScriptValue) -> Vec<(String, ScriptValue)> {
    match value {
        ScriptValue::Ecma(_) => Vec::new(),
        ScriptValue::Object(cell) => cell.borrow().get_own_members(),
        ScriptValue::Function(cell) => cell.borrow().object.get_own_members(),
        ScriptValue::Array(cell) => cell.borrow().object.get_own_members(),
        ScriptValue::Display(cell) => cell.borrow().object.get_own_members(),
        ScriptValue::Stage(cell) => cell.borrow().display.object.get_own_members(),
        ScriptValue::DepthAdapter(cell) => cell.borrow().object.get_own_members(),
    }
}

/// Member on this value only (Java
/// `getThisMember` dispatch, incl. the `Stage`
/// frame override).
#[must_use]
pub fn value_get_this_member(value: &ScriptValue, name: &str) -> Option<ScriptValue> {
    match value {
        ScriptValue::Ecma(_) => None,
        ScriptValue::Object(cell) => cell.borrow().get_this_member(name),
        ScriptValue::Function(cell) => cell.borrow().object.get_this_member(name),
        ScriptValue::Array(cell) => cell.borrow().object.get_this_member(name),
        ScriptValue::Display(cell) => cell.borrow().object.get_this_member(name),
        ScriptValue::Stage(cell) => cell.borrow().get_this_member(name),
        ScriptValue::DepthAdapter(cell) => cell.borrow().object.get_this_member(name),
    }
}

/// Sets an own member (Java terminal
/// `members.put` in `setMember`).
pub fn value_set_this_member(value: &ScriptValue, name: &str, member: ScriptValue) {
    match value {
        ScriptValue::Ecma(_) => {}
        ScriptValue::Object(cell) => cell.borrow_mut().set_own_member(name, member),
        ScriptValue::Function(cell) => {
            cell.borrow_mut().object.set_own_member(name, member);
        }
        ScriptValue::Array(cell) => {
            cell.borrow_mut().object.set_own_member(name, member);
        }
        ScriptValue::Display(cell) => {
            cell.borrow_mut().object.set_own_member(name, member);
        }
        ScriptValue::Stage(cell) => {
            cell.borrow_mut()
                .display
                .object
                .set_own_member(name, member);
        }
        ScriptValue::DepthAdapter(cell) => {
            cell.borrow_mut().object.set_own_member(name, member);
        }
    }
}

/// Removes an own member (Java terminal
/// `members.remove` in `removeMember`).
pub fn value_remove_this_member(value: &ScriptValue, name: &str) {
    match value {
        ScriptValue::Ecma(_) => {}
        ScriptValue::Object(cell) => cell.borrow_mut().remove_own_member(name),
        ScriptValue::Function(cell) => {
            cell.borrow_mut().object.remove_own_member(name);
        }
        ScriptValue::Array(cell) => {
            cell.borrow_mut().object.remove_own_member(name);
        }
        ScriptValue::Display(cell) => {
            cell.borrow_mut().object.remove_own_member(name);
        }
        ScriptValue::Stage(cell) => {
            cell.borrow_mut().display.object.remove_own_member(name);
        }
        ScriptValue::DepthAdapter(cell) => {
            cell.borrow_mut().object.remove_own_member(name);
        }
    }
}

/// Gets a member by path (Java `getMember`
/// dispatch incl. the `ActionScriptArray`
/// numeric override).
#[must_use]
pub fn value_get_member(value: &ScriptValue, path: &str) -> ScriptValue {
    if let ScriptValue::Array(cell) = value
        && let Some(index) = parse_array_index(path)
    {
        return cell.borrow().get_value_at_index(index);
    }
    let parts = split_member_path(path);
    let mut current = value.clone();
    for part in parts.iter().take(parts.len().saturating_sub(1)) {
        let next = value_get_member(&current, part);
        if !value_is_object_like(&next) {
            return ScriptValue::undefined();
        }
        current = next;
    }
    let last = parts.last().map_or("", String::as_str);
    value_get_this_member(&current, last).unwrap_or_else(ScriptValue::undefined)
}

/// Sets a member by path (Java `setMember`
/// dispatch incl. the array numeric override;
/// non-object intermediates abort silently as
/// upstream).
pub fn value_set_member(value: &ScriptValue, path: &str, member: ScriptValue) {
    if let ScriptValue::Array(cell) = value
        && let Some(index) = parse_array_index(path)
    {
        cell.borrow_mut().set_value_at_index(index, member);
        return;
    }
    let parts = split_member_path(path);
    let mut current = value.clone();
    for part in parts.iter().take(parts.len().saturating_sub(1)) {
        let next = value_get_member(&current, part);
        if !value_is_object_like(&next) {
            return;
        }
        current = next;
    }
    let last = parts.last().map_or("", String::as_str);
    value_set_this_member(&current, last, member);
}

/// Removes a member by path (Java
/// `removeMember` dispatch).
pub fn value_remove_member(value: &ScriptValue, path: &str) {
    let parts = split_member_path(path);
    remove_member_parts(value, &parts);
}

fn remove_member_parts(value: &ScriptValue, parts: &[String]) {
    let Some((first, rest)) = parts.split_first() else {
        return;
    };
    if rest.is_empty() {
        value_remove_this_member(value, first);
        return;
    }
    let member = value_get_member(value, first);
    if value_is_object_like(&member) {
        remove_member_parts(&member, rest);
    }
}

/// Path to a member by identity (Java
/// `getMemberPath`).
#[must_use]
pub fn value_get_member_path(root: &ScriptValue, target: &ScriptValue) -> Option<String> {
    if value_same_object(root, target) {
        return Some(String::new());
    }
    for (name, member) in value_own_members(root) {
        if value_same_object(&member, target) {
            return Some(name);
        }
        if value_is_object_like(&member)
            && let Some(rest) = value_get_member_path(&member, target)
        {
            return Some(format!("{name}.{rest}"));
        }
    }
    None
}

/// Member names (Java `enumerate` dispatch:
/// `Stage` frame names, `ActionScriptArray`
/// members + indices, base members otherwise).
#[must_use]
pub fn value_enumerate(value: &ScriptValue) -> Vec<String> {
    match value {
        ScriptValue::Ecma(_) => Vec::new(),
        ScriptValue::Object(cell) => cell.borrow().enumerate(),
        ScriptValue::Function(cell) => cell.borrow().object.enumerate(),
        ScriptValue::Array(cell) => cell.borrow().enumerate(),
        ScriptValue::Display(cell) => cell.borrow().object.enumerate(),
        ScriptValue::Stage(cell) => cell.borrow().enumerate(),
        ScriptValue::DepthAdapter(cell) => cell.borrow().object.enumerate(),
    }
}

/// Clears an object-like value's own members and
/// properties (Java `clear()` on the
/// `ActionScriptObject`; target of
/// `clearMembers` recursion).
pub fn clear_object_like(value: &ScriptValue) {
    match value {
        ScriptValue::Ecma(_) => {}
        ScriptValue::Object(cell) => cell.borrow_mut().clear(),
        ScriptValue::Function(cell) => cell.borrow_mut().object.clear(),
        ScriptValue::Array(cell) => cell.borrow_mut().object.clear(),
        ScriptValue::Display(cell) => cell.borrow_mut().object.clear(),
        ScriptValue::Stage(cell) => cell.borrow_mut().display.object.clear(),
        ScriptValue::DepthAdapter(cell) => cell.borrow_mut().object.clear(),
    }
}

/// Primitive ECMA view for result computations
/// (Java `toPrimitive` fallback; objects use the
/// documented `"[object Object]"` stand-in).
#[must_use]
pub fn value_to_ecma_primitive(value: &ScriptValue) -> EcmaValue {
    match value {
        ScriptValue::Ecma(ecma) => ecma.clone(),
        _ => EcmaValue::Str("[object Object]".to_string()),
    }
}

/// AS2 number conversion (Java
/// `EcmaScript.toNumberAs2`).
#[must_use]
pub fn value_to_number_as2(value: &ScriptValue) -> f64 {
    match value {
        ScriptValue::Ecma(ecma) => to_number_as2(ecma),
        _ => f64::NAN,
    }
}

/// String conversion (Java `EcmaScript.toString`).
#[must_use]
pub fn value_to_string(value: &ScriptValue) -> String {
    match value {
        ScriptValue::Ecma(ecma) => ecma.to_string_value(),
        _ => "[object Object]".to_string(),
    }
}

/// Boolean conversion (Java `EcmaScript.toBoolean`).
#[must_use]
pub fn value_to_boolean(value: &ScriptValue) -> bool {
    match value {
        ScriptValue::Ecma(ecma) => to_boolean(ecma),
        _ => true,
    }
}

/// Int32 conversion (Java `EcmaScript.toInt32`
/// via `toUint32`).
#[must_use]
pub fn value_to_int32(value: &ScriptValue) -> i32 {
    // Java (int) cast of the uint32 wraps to signed.
    value_to_uint32(value).cast_signed()
}

/// Uint32 conversion (Java `EcmaScript.toUint32`:
/// NaN/±0/infinite map to 0, otherwise truncate
/// toward zero and mask to 32 bits).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java (long)(double) narrowing + mask mirrors EcmaScript.toUint32"
)]
pub fn value_to_uint32(value: &ScriptValue) -> u32 {
    let n = value_to_number_as2(value);
    if n.is_nan() || n == 0.0 || n.is_infinite() {
        return 0;
    }
    // Java: (long)(signum(n) * floor(abs(n))) & 0xffffffff
    let truncated = (n.signum() * n.abs().floor()) as i64;
    (truncated & 0xffff_ffff) as u32
}

/// `typeof` result name (Java
/// `TypeOfActionItem.getResult` / `EcmaScript.typeString`).
#[must_use]
pub fn value_typeof_name(value: &ScriptValue) -> EcmaValue {
    match value {
        ScriptValue::Ecma(ecma) => TypeOfActionItem::java_get_result(ecma),
        _ => EcmaValue::Str("object".to_string()),
    }
}

/// Array value constructor helper (Java
/// `new ActionScriptArray()` pushed by
/// `ActionInitArray.execute`).
#[must_use]
pub fn new_array_value() -> ScriptValue {
    ScriptValue::Array(std::rc::Rc::new(std::cell::RefCell::new(
        ActionScriptArray::new(),
    )))
}

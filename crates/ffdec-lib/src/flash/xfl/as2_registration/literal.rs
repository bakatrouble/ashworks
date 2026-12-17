// SPDX-License-Identifier: LGPL-3.0-or-later
//! Literal extraction helpers (Java
//! `As2ComponentConverter.literal` /
//! `parameterValue` / `emptyArray`).
//!
//! Documented deviation: Java distinguishes
//! `Long`/`Integer` results (rendered via
//! `EcmaScript.toString`); the port `EcmaValue`
//! folds them into `Number`, rendered with the
//! ECMA number-to-string conversion.

use crate::flash::EcmaValue;
use crate::flash::action::model::direct_value_action_item::DirectValueActionItem;
use crate::flash::action::model::init_array_action_item::InitArrayActionItem;
use crate::flash::action::model::new_object_action_item::NewObjectActionItem;
use crate::flash::xfl::component_definition::ComponentParameter;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::true_item::TrueItem;

/// Literal string form of a direct-value item
/// (Java `literal`).
#[must_use]
pub fn literal(item: &dyn GraphTargetItem) -> Option<String> {
    let is_literal_item = item
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .is_some()
        || item.as_any().downcast_ref::<TrueItem>().is_some()
        || item.as_any().downcast_ref::<FalseItem>().is_some();
    if !is_literal_item {
        return None;
    }
    match item.get_result()? {
        EcmaValue::Str(text) => Some(text),
        EcmaValue::Bool(value) => Some(value.to_string()),
        EcmaValue::Number(number) => Some(EcmaValue::Number(number).to_string_value()),
        _ => None,
    }
}

/// Parameter value string (Java `parameterValue`).
#[must_use]
pub fn parameter_value(
    item: &dyn GraphTargetItem,
    parameter: &ComponentParameter,
) -> Option<String> {
    if parameter.parameter_type == "Array" && empty_array(item) {
        return Some(String::new());
    }
    if parameter.parameter_type == "Array"
        && let Some(init_array) = item.as_any().downcast_ref::<InitArrayActionItem>()
    {
        let mut values = Vec::new();
        for child in &init_array.values {
            let value = literal(child.as_ref())?;
            // Keep complex/ambiguous arrays as
            // ActionScript rather than flattening
            // values which the Inspector cannot
            // round-trip (Java rationale).
            if value.contains(',') || value.contains('\n') || value.contains('\r') {
                return None;
            }
            values.push(value);
        }
        return Some(values.join(","));
    }
    literal(item)
}

/// Whether the item is `new Array()` (Java
/// `emptyArray`).
#[must_use]
pub fn empty_array(item: &dyn GraphTargetItem) -> bool {
    let Some(new_object) = item.as_any().downcast_ref::<NewObjectActionItem>() else {
        return false;
    };
    new_object.arguments.is_empty()
        && literal(new_object.object_name.as_ref())
            .is_some_and(|name| name.eq_ignore_ascii_case("Array"))
}

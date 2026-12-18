// SPDX-License-Identifier: LGPL-3.0-or-later
//! Single-initializer recognition (Java
//! `ComponentConverter.readInitializer` /
//! `scalarValue` / `inspectorGuard`).
//!
//! Documented deviations: `scalarValue` number
//! rendering uses ECMA number-to-string (Java
//! `String.valueOf(Double)` appends `.0` for
//! integral values); a missing method-info entry
//! yields `None` (Java throws).

use std::collections::HashMap;

use abc::structured::Trait;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::clauses::try_avm2_item::TryAvm2Item;
use crate::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::string_avm2_item::StringAvm2Item;
use crate::flash::abc::avm2::model::undefined_avm2_item::UndefinedAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::{ScriptPack, find_body_rc};
use crate::flash::swf::Swf;
use crate::flash::xfl::component_collection::ComponentCollectionResult;
use crate::flash::xfl::component_definition::{ComponentDefinition, ComponentParameter};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::integer_value_type_item::IntegerValueTypeItem;
use crate::graph::model::true_item::TrueItem;

use super::{
    Initializer, convert_method, instance_name, is_number_value_item, item_name, name_of_trait,
};

/// Recognizes one `__setProp_*` initializer method
/// (Java `readInitializer`); `fields` maps instance
/// field names to component definitions.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "faithful port of the Java readInitializer body"
)]
pub(super) fn read_initializer(
    swf: &Swf,
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    class_index: i32,
    trait_: &Trait,
    fields: &HashMap<String, std::sync::Arc<ComponentDefinition>>,
    deobfuscation_mode: i32,
) -> Option<Initializer> {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    if !name_of_trait(&pool, trait_).starts_with("__setProp_") {
        return None;
    }
    let method_index = trait_.method_info();
    let method = pack.abc.methods.get(usize::try_from(method_index).ok()?)?;
    if !method.params.is_empty() {
        return None;
    }
    let items = convert_method(
        swf,
        abc_index,
        pack,
        class_index,
        method_index,
        deobfuscation_mode,
    )?;
    let body = std::sync::Arc::new((*find_body_rc(&pack.abc, method_index)?).clone());
    let mut result = Initializer {
        instance_name: None,
        body,
        definition: std::sync::Arc::new(ComponentDefinition::default()),
        values: Vec::new(),
    };
    let mut found_definition: Option<std::sync::Arc<ComponentDefinition>> = None;
    for item in &items {
        if let Some(set) = item.as_any().downcast_ref::<SetPropertyAvm2Item>() {
            let instance = instance_name(set.object.as_ref());
            if let Some(instance) = instance
                && let Some(definition) = fields.get(&instance)
            {
                found_definition = Some(definition.clone());
                break;
            }
        }
    }
    result.definition = found_definition?;
    let runtime_parameters = result
        .definition
        .parameters
        .iter()
        .filter(|parameter| {
            parameter.parameter_type != "Video Preview"
                && parameter.parameter_type != "Video Cue Points"
        })
        .count();
    let mut start = 0usize;
    while start < items.len()
        && items[start]
            .as_any()
            .downcast_ref::<DeclarationAvm2Item>()
            .is_some()
    {
        let Some(declaration) = items[start].as_any().downcast_ref::<DeclarationAvm2Item>() else {
            break;
        };
        let assignment = declaration
            .assignment
            .as_any()
            .downcast_ref::<SetLocalAvm2Item>()?;
        if assignment.reg_index <= 0 {
            return None;
        }
        let value = assignment
            .base()
            .value
            .as_ref()
            .map(|value| value.get_not_coerced())?;
        let is_nullish = value.as_any().downcast_ref::<NullAvm2Item>().is_some()
            || value.as_any().downcast_ref::<UndefinedAvm2Item>().is_some()
            || value
                .as_any()
                .downcast_ref::<IntegerValueAvm2Item>()
                .is_some_and(|item| item.int_value() == 0);
        if !is_nullish {
            return None;
        }
        start += 1;
    }
    if start + 2 > items.len() {
        return None;
    }
    let mut i = start + 1;
    while i < items.len() - 1 {
        let mut collection: Option<ComponentCollectionResult> = None;
        if items[i]
            .as_any()
            .downcast_ref::<SetPropertyAvm2Item>()
            .is_none()
        {
            collection = ComponentCollectionResult::read(&pool, &items, i);
            collection.as_ref()?;
            i += 4;
        }
        let set = items[i].as_any().downcast_ref::<SetPropertyAvm2Item>()?;
        let instance = instance_name(set.object.as_ref());
        let parameter_name = item_name(set.property_name.as_ref());
        let (Some(instance), Some(parameter_name)) = (instance, parameter_name) else {
            return None;
        };
        let schema = result.definition.parameter(&parameter_name)?;
        let fields_match = fields
            .get(&instance)
            .is_some_and(|definition| std::sync::Arc::ptr_eq(definition, &result.definition));
        if !fields_match
            || (result.instance_name.is_some()
                && result.instance_name.as_deref() != Some(instance.as_str()))
            || result.values.iter().any(|(key, _)| key == &parameter_name)
        {
            return None;
        }
        let value = match &collection {
            Some(collection) => collection.serialize(schema)?,
            None => scalar_value(schema, set.base().value.as_deref()?)?,
        };
        result.instance_name = Some(instance);
        result.values.push((parameter_name, value));
        i += 1;
    }
    if result.values.len() != runtime_parameters {
        return None;
    }
    let instance_name = result.instance_name.as_deref()?;
    if !inspector_guard(items[start].as_ref(), instance_name, true)
        || !inspector_guard(items[items.len() - 1].as_ref(), instance_name, false)
    {
        return None;
    }
    Some(result)
}

/// Literal parameter value (Java `scalarValue`).
fn scalar_value(parameter: &ComponentParameter, item: &dyn GraphTargetItem) -> Option<String> {
    match parameter.parameter_type.as_str() {
        "Boolean" => {
            if item.as_any().downcast_ref::<TrueItem>().is_some()
                || item.as_any().downcast_ref::<FalseItem>().is_some()
            {
                item.get_result().map(|result| result.to_string_value())
            } else {
                None
            }
        }
        "String" | "Video Content Path" | "Video Skin" | "List" => {
            if parameter.parameter_type == "List"
                && (item.as_any().downcast_ref::<TrueItem>().is_some()
                    || item.as_any().downcast_ref::<FalseItem>().is_some())
            {
                let boolean_value = item.get_result()?.to_string_value();
                let enumeration = parameter.attribute("enumeration").unwrap_or_default();
                return java_split_commas(enumeration)
                    .contains(&boolean_value)
                    .then_some(boolean_value);
            }
            let string_item = item.as_any().downcast_ref::<StringAvm2Item>()?;
            let EcmaValue::Str(value) = string_item.get_result()? else {
                return None;
            };
            match parameter.attribute("enumeration") {
                None => Some(value),
                Some(enumeration) => java_split_commas(enumeration)
                    .contains(&value)
                    .then_some(value),
            }
        }
        "Number" => {
            if is_number_value_item(item) && matches!(item.get_result(), Some(EcmaValue::Number(_)))
            {
                item.get_result().map(|result| result.to_string_value())
            } else {
                None
            }
        }
        "Color" => {
            if is_number_value_item(item)
                && let Some(EcmaValue::Number(number)) = item.get_result()
            {
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "Java (long) cast of the double color value"
                )]
                let color = number as i64;
                if (0..=0xFF_FFFF).contains(&color) {
                    return Some(format!("#{color:06X}"));
                }
            }
            None
        }
        _ => None,
    }
}

/// Java `String.split(",")` (trailing empty strings
/// removed).
fn java_split_commas(value: &str) -> Vec<String> {
    let mut parts: Vec<String> = value.split(',').map(str::to_string).collect();
    while parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    // Java: "".split(",") yields [""], handled by the
    // trailing-pop loop above only when non-empty;
    // mirror by restoring the single empty element.
    if parts.is_empty() && value.is_empty() {
        parts.push(String::new());
    }
    parts
}

/// Component-inspector setter guard (Java
/// `inspectorGuard`).
fn inspector_guard(item: &dyn GraphTargetItem, instance: &str, value: bool) -> bool {
    let Some(try_item) = item.as_any().downcast_ref::<TryAvm2Item>() else {
        return false;
    };
    let Some(try_commands) = &try_item.try_commands else {
        return false;
    };
    if try_commands.len() != 1
        || try_item
            .finally_commands
            .as_ref()
            .is_some_and(|commands| !commands.is_empty())
        || try_item.catch_commands.len() != 1
        || !try_item.catch_commands[0].is_empty()
    {
        return false;
    }
    let Some(set) = try_commands[0]
        .as_any()
        .downcast_ref::<SetPropertyAvm2Item>()
    else {
        return false;
    };
    let assigned = set.base().value.as_deref();
    let value_matches = if value {
        assigned.is_some_and(|item| item.as_any().downcast_ref::<TrueItem>().is_some())
    } else {
        assigned.is_some_and(|item| item.as_any().downcast_ref::<FalseItem>().is_some())
    };
    instance_name(set.object.as_ref()).as_deref() == Some(instance)
        && item_name(set.property_name.as_ref()).as_deref() == Some("componentInspectorSetting")
        && value_matches
}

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

use ash_abc_core::structured::Trait;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::traits::trait_convert::script_pack::{ScriptPack, find_body_rc};
use crate::flash::swf::Swf;
use crate::flash::xfl::component_collection::ComponentCollectionResult;
use crate::flash::xfl::component_definition::{ComponentDefinition, ComponentParameter};
use crate::ir::query;
use crate::ir::{ExprKind, ExprRef, Lit, Stmt};

use super::{
    Initializer, convert_method, instance_name, is_number_value_item, item_name, name_of_trait,
    stmt_assign_parts, stmt_set_local_parts, uncoerced,
};

/// Recognizes one `__setProp_*` initializer method
/// (Java `readInitializer`); `fields` maps instance
/// field names to component definitions.
/// Conversion phase of [`read_initializer`]: the
/// `__setProp_` gate, method fetch, body conversion.
fn convert_initializer_body(
    swf: &Swf,
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    class_index: i32,
    trait_: &Trait,
    deobfuscation_mode: i32,
) -> Option<(
    crate::ir::Body,
    std::sync::Arc<ash_abc_core::structured::MethodBody>,
    Avm2ConstantPool,
)> {
    let pool = Avm2ConstantPool::new(pack.abc.clone());
    if !name_of_trait(&pool, trait_).starts_with("__setProp_") {
        return None;
    }
    let method_index = trait_.method_info();
    let method = pack.abc.methods.get(usize::try_from(method_index).ok()?)?;
    if !method.params.is_empty() {
        return None;
    }
    let converted = convert_method(
        swf,
        abc_index,
        pack,
        class_index,
        method_index,
        deobfuscation_mode,
    )?;
    let body = std::sync::Arc::new((*find_body_rc(&pack.abc, method_index)?).clone());
    Some((converted, body, pool))
}

/// Definition-finding phase of [`read_initializer`].
fn find_initializer_definition(
    items: &[Stmt],
    fields: &HashMap<String, std::sync::Arc<ComponentDefinition>>,
) -> Option<std::sync::Arc<ComponentDefinition>> {
    for item in items {
        if let Some((target, _, init_property)) = stmt_assign_parts(item)
            && !init_property
            && let ExprKind::Member {
                base: Some(base), ..
            } = &target.kind
        {
            let instance = instance_name(base);
            if let Some(instance) = instance
                && let Some(definition) = fields.get(&instance)
            {
                return Some(definition.clone());
            }
        }
    }
    None
}

/// Declaration-skip phase of [`read_initializer`]:
/// returns the index after the nullish declaration
/// prefix.
fn skip_declaration_prefix(items: &[Stmt]) -> Option<usize> {
    let mut start = 0usize;
    while start < items.len() && is_declaration_stmt(&items[start]) {
        let (reg, value) = stmt_set_local_parts(&items[start])?;
        if reg <= 0 {
            return None;
        }
        let value = uncoerced(value.as_ref()?);
        let is_nullish = matches!(
            &value.kind,
            ExprKind::Lit(Lit::Null | Lit::Undefined | Lit::Int(0, _, _))
        );
        if !is_nullish {
            return None;
        }
        start += 1;
    }
    Some(start)
}

pub(super) fn read_initializer(
    swf: &Swf,
    abc_index: &AbcIndexing,
    pack: &ScriptPack,
    class_index: i32,
    trait_: &Trait,
    fields: &HashMap<String, std::sync::Arc<ComponentDefinition>>,
    deobfuscation_mode: i32,
) -> Option<Initializer> {
    let (converted, body, pool) = convert_initializer_body(
        swf,
        abc_index,
        pack,
        class_index,
        trait_,
        deobfuscation_mode,
    )?;
    let items = &converted.stmts;
    let mut result = Initializer {
        instance_name: None,
        body,
        definition: std::sync::Arc::new(ComponentDefinition::default()),
        values: Vec::new(),
    };
    result.definition = find_initializer_definition(items, fields)?;
    let runtime_parameters = result
        .definition
        .parameters
        .iter()
        .filter(|parameter| {
            parameter.parameter_type != "Video Preview"
                && parameter.parameter_type != "Video Cue Points"
        })
        .count();
    let start = skip_declaration_prefix(items)?;
    if start + 2 > items.len() {
        return None;
    }
    let mut i = start + 1;
    while i < items.len() - 1 {
        let mut collection: Option<ComponentCollectionResult> = None;
        if !is_set_property_stmt(&items[i]) {
            collection = ComponentCollectionResult::read(&pool, items, i);
            collection.as_ref()?;
            i += 4;
        }
        let (target, set_value, _) = stmt_assign_parts(&items[i])?;
        let instance = match &target.kind {
            ExprKind::Member {
                base: Some(base), ..
            } => instance_name(base),
            _ => None,
        };
        let parameter_name = item_name(&target);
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
            None => scalar_value(schema, set_value.as_ref()?)?,
        };
        result.instance_name = Some(instance);
        result.values.push((parameter_name, value));
        i += 1;
    }
    if result.values.len() != runtime_parameters {
        return None;
    }
    let instance_name = result.instance_name.as_deref()?;
    if !inspector_guard(&items[start], instance_name, true)
        || !inspector_guard(&items[items.len() - 1], instance_name, false)
    {
        return None;
    }
    Some(result)
}

/// Literal parameter value (Java `scalarValue`).
fn scalar_value(parameter: &ComponentParameter, item: &ExprRef) -> Option<String> {
    match parameter.parameter_type.as_str() {
        "Boolean" => {
            if matches!(item.kind, ExprKind::Lit(Lit::Bool(_))) {
                query::const_ecma_value(item).map(|result| result.to_string_value())
            } else {
                None
            }
        }
        "String" | "Video Content Path" | "Video Skin" | "List" => {
            if parameter.parameter_type == "List"
                && matches!(item.kind, ExprKind::Lit(Lit::Bool(_)))
            {
                let boolean_value = query::const_ecma_value(item)?.to_string_value();
                let enumeration = parameter.attribute("enumeration").unwrap_or_default();
                return java_split_commas(enumeration)
                    .contains(&boolean_value)
                    .then_some(boolean_value);
            }
            let ExprKind::Lit(Lit::Str(value)) = &item.kind else {
                return None;
            };
            let value = value.to_string();
            match parameter.attribute("enumeration") {
                None => Some(value),
                Some(enumeration) => java_split_commas(enumeration)
                    .contains(&value)
                    .then_some(value),
            }
        }
        "Number" => {
            if is_number_value_item(item)
                && matches!(query::const_ecma_value(item), Some(EcmaValue::Number(_)))
            {
                query::const_ecma_value(item).map(|result| result.to_string_value())
            } else {
                None
            }
        }
        "Color" => {
            if is_number_value_item(item)
                && let Some(EcmaValue::Number(number)) = query::const_ecma_value(item)
            {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "(long) cast of the double color value"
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
fn inspector_guard(item: &Stmt, instance: &str, value: bool) -> bool {
    let Stmt::Try {
        body: try_commands,
        catches,
        finally,
    } = item
    else {
        return false;
    };
    if try_commands.len() != 1
        || finally
            .as_ref()
            .is_some_and(|commands| !commands.is_empty())
        || catches.len() != 1
        || !catches[0].body.is_empty()
    {
        return false;
    }
    let Some((target, assigned, _)) = stmt_assign_parts(&try_commands[0]) else {
        return false;
    };
    let value_matches = matches!(
        assigned.as_ref().map(|value| &value.kind),
        Some(ExprKind::Lit(Lit::Bool(b))) if *b == value
    );
    let instance_ok = match &target.kind {
        ExprKind::Member {
            base: Some(base), ..
        } => instance_name(base).as_deref() == Some(instance),
        _ => false,
    };
    instance_ok
        && item_name(&target).as_deref() == Some("componentInspectorSetting")
        && value_matches
}

/// Whether a statement is a declaration-wrapped
/// set-local.
fn is_declaration_stmt(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::AssignLocal { declared, .. } => *declared,
        Stmt::Expr(e) => matches!(
            &e.kind,
            ExprKind::AssignLocal {
                declared_ty: Some(_),
                ..
            }
        ),
        _ => false,
    }
}

/// Whether a statement is a set-property assignment
/// (not init-property).
fn is_set_property_stmt(stmt: &Stmt) -> bool {
    stmt_assign_parts(stmt).is_some_and(|(target, _, init_property)| {
        !init_property && matches!(target.kind, ExprKind::Member { .. })
    })
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slot/const/namespace declaration tokens (Java
//! `TraitSlotConst.toString`).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Trait};
use genco::quote;
use genco_as3::Tokens;
use genco_as3::helpers::{Binding, NamespaceItem, VariablesItem};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::traits::trait_convert::TRAIT_SCRIPT_INITIALIZER;
use crate::flash::abc::types::traits::trait_convert::value_kind::{
    is_namespace_value_kind, value_kind_as_string,
};
use crate::graph::dotted_chain::DottedChain;
use crate::ir::ExprKind;

use super::super::namespaces::GeneratedNamespaces;
use super::common::{assigned_value_tokens, modifiers_string, wrap_metadata};
use super::items::assigned_value_tokens_ir;

/// Slot/const/namespace trait declaration tokens.
#[allow(
    clippy::too_many_arguments,
    reason = "Java TraitSlotConst.toString arity mirrors the upstream signature"
)]
#[must_use]
pub fn slot_const_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    fully_qualified_names: &[DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let pool = Avm2ConstantPool::new(abc.clone());
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let mut show_modifier = true;
    if class_index == -1 {
        let ns_index = pool.multiname_namespace_index(name_index);
        if ns_index == 0 {
            show_modifier = false;
        } else {
            let kind = pool.namespace_kind(ns_index);
            if kind != 22 && kind != 23 {
                show_modifier = false;
            }
        }
    }
    let mods = if show_modifier {
        modifiers_string(
            abc,
            &pool,
            trait_,
            is_static,
            inside_interface,
            class_index,
            script_index,
        )
    } else {
        String::new()
    };
    let assigned = convert_data.assigned_value(&TraitKey::of(trait_));
    if class_index == -1
        && let Some(assignment) = assigned
        && assignment.initializer == TRAIT_SCRIPT_INITIALIZER
        && assignment
            .value
            .as_any()
            .downcast_ref::<NewFunctionAvm2Item>()
            .is_some()
    {
        let decl = assigned_value_tokens(
            abc,
            abc_index,
            assignment,
            swf_version,
            class_index,
            script_index,
            fully_qualified_names,
            generated,
        );
        return wrap_metadata(abc, &pool, trait_, decl);
    }
    let is_namespace_decl =
        is_namespace_value_kind(trait_.value_kind) && trait_.type_or_target == 0;
    let plain_name = pool.multiname_get_name(name_index, &HashSet::new(), &[], false, true);
    let has_namespace_value = trait_.value_kind == 0x08
        && pool.namespace_kind(i32::try_from(trait_.value).unwrap_or(0)) == 23;
    let has_value = assigned.is_some() || (trait_.value_kind != 0 && !has_namespace_value);
    let initializer = if has_value {
        if let Some(assignment) = assigned {
            Some(assigned_value_tokens(
                abc,
                abc_index,
                assignment,
                swf_version,
                class_index,
                script_index,
                fully_qualified_names,
                generated,
            ))
        } else {
            let text = value_kind_as_string(&pool, abc, trait_.value, trait_.value_kind);
            Some(quote!($text))
        }
    } else {
        None
    };
    let modifiers = mods.trim_end();
    let decl = if is_namespace_decl {
        NamespaceItem::tokens(modifiers, &plain_name, initializer.as_ref())
    } else {
        let type_str = if trait_.type_or_target == 0 {
            String::from("*")
        } else {
            pool.multiname_get_name(
                i32::try_from(trait_.type_or_target).unwrap_or(0),
                &HashSet::new(),
                fully_qualified_names,
                false,
                true,
            )
        };
        let binding = Binding {
            name: &plain_name,
            ty: Some(&type_str),
            value: initializer.as_ref(),
        };
        VariablesItem::tokens(modifiers, trait_.tag() == 6, &[binding])
    };
    wrap_metadata(abc, &pool, trait_, decl)
}

/// IR form of [`slot_const_tokens`]: the assigned value
/// (when present) is already structured.
#[allow(
    clippy::too_many_arguments,
    reason = "Java TraitSlotConst.toString arity mirrors the upstream signature"
)]
#[must_use]
pub fn slot_const_tokens_ir(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    assigned: Option<&AssignedValueIr>,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    fully_qualified_names: &[DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let pool = Avm2ConstantPool::new(abc.clone());
    let name_index = i32::try_from(trait_.name).unwrap_or(0);
    let mut show_modifier = true;
    if class_index == -1 {
        let ns_index = pool.multiname_namespace_index(name_index);
        if ns_index == 0 {
            show_modifier = false;
        } else {
            let kind = pool.namespace_kind(ns_index);
            if kind != 22 && kind != 23 {
                show_modifier = false;
            }
        }
    }
    let mods = if show_modifier {
        modifiers_string(
            abc,
            &pool,
            trait_,
            is_static,
            inside_interface,
            class_index,
            script_index,
        )
    } else {
        String::new()
    };
    if class_index == -1
        && let Some(assignment) = assigned
        && assignment.initializer == TRAIT_SCRIPT_INITIALIZER
        && matches!(assignment.value.kind, ExprKind::FunctionRef { .. })
    {
        let decl = assigned_value_tokens_ir(
            abc,
            abc_index,
            assignment,
            swf_version,
            class_index,
            script_index,
            fully_qualified_names,
            generated,
        );
        return wrap_metadata(abc, &pool, trait_, decl);
    }
    let is_namespace_decl =
        is_namespace_value_kind(trait_.value_kind) && trait_.type_or_target == 0;
    let plain_name = pool.multiname_get_name(name_index, &HashSet::new(), &[], false, true);
    let has_namespace_value = trait_.value_kind == 0x08
        && pool.namespace_kind(i32::try_from(trait_.value).unwrap_or(0)) == 23;
    let has_value = assigned.is_some() || (trait_.value_kind != 0 && !has_namespace_value);
    let initializer = if has_value {
        if let Some(assignment) = assigned {
            Some(assigned_value_tokens_ir(
                abc,
                abc_index,
                assignment,
                swf_version,
                class_index,
                script_index,
                fully_qualified_names,
                generated,
            ))
        } else {
            let text = value_kind_as_string(&pool, abc, trait_.value, trait_.value_kind);
            Some(quote!($text))
        }
    } else {
        None
    };
    let modifiers = mods.trim_end();
    let decl = if is_namespace_decl {
        NamespaceItem::tokens(modifiers, &plain_name, initializer.as_ref())
    } else {
        let type_str = if trait_.type_or_target == 0 {
            String::from("*")
        } else {
            pool.multiname_get_name(
                i32::try_from(trait_.type_or_target).unwrap_or(0),
                &HashSet::new(),
                fully_qualified_names,
                false,
                true,
            )
        };
        let binding = Binding {
            name: &plain_name,
            ty: Some(&type_str),
            value: initializer.as_ref(),
        };
        VariablesItem::tokens(modifiers, trait_.tag() == 6, &[binding])
    };
    wrap_metadata(abc, &pool, trait_, decl)
}

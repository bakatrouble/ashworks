// SPDX-License-Identifier: LGPL-3.0-or-later
//! Prep/setslot/prop helpers of
//! `promote_trait_initializers_ir` (split for the
//! layout limit).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_name_resolution::is_slot_const_trait;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::convert_data::TraitKey;
use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_INSTANCE_INITIALIZER, TRAIT_SCRIPT_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::local_data::{RenderState, SharedContext};
use ash_abc_core::structured::MethodBody;

use crate::ir::{ExprKind, ExprRef, Stmt};

use super::to_graph_ir_promote::{
    assign_parts, put_assigned, rename_function_ref, trait_name, with_value,
};
use super::to_graph_ir_promote_loop::{
    PromoteTraitInitializersIrInputs, PromoteTraitInitializersIrOutputs,
};
use super::to_graph_ir_promote_scan::{
    collect_uninitialized_inherited_names, collect_uninitialized_instance_slot_names, has_assigned,
    is_declaration_stmt, is_set_local_stmt, is_store_new_activation, tree_bails,
    tree_has_method_local,
};

/// Prep bundle of [`promote_trait_initializers_ir`].
pub(super) struct PromotePrep {
    pub(super) init_classes: Vec<(Option<String>, Vec<Trait>)>,
    pub(super) activation: Vec<String>,
    pub(super) uninitialized_inherited: HashSet<String>,
}

/// Prep phase of [`promote_trait_initializers_ir`].
pub(super) fn promote_prep<S: std::hash::BuildHasher + Clone>(
    class_index: i32,
    body: Option<&MethodBody>,
    init_trait_classes: &[i32],
    inputs: &PromoteTraitInitializersIrInputs<'_, S>,
    outputs: &PromoteTraitInitializersIrOutputs<'_>,
) -> PromotePrep {
    // (class name, traits) pairs; `None` = own traits.
    let mut init_class_names: Vec<(Option<String>, Vec<Trait>)> = Vec::new();
    if inputs.initializer_type == TRAIT_SCRIPT_INITIALIZER {
        for c in init_trait_classes {
            if let (Some(instance), Some(class)) = (
                inputs
                    .abc
                    .instances
                    .get(usize::try_from(*c).unwrap_or(usize::MAX)),
                inputs
                    .abc
                    .classes
                    .get(usize::try_from(*c).unwrap_or(usize::MAX)),
            ) {
                let name = inputs.constants.multiname_get_name(
                    i32::try_from(instance.name).unwrap_or(-1),
                    inputs.used_deobfuscations,
                    &[],
                    true,
                    true,
                );
                init_class_names.push((Some(name), class.traits.clone()));
            }
        }
    }
    init_class_names.push((None, inputs.init_traits.to_vec()));

    let activation_names: Vec<String> = body.map_or_else(Vec::new, |body| {
        body.traits
            .iter()
            .filter(|t| t.name > 0)
            .map(|t| trait_name(inputs.constants, inputs.used_deobfuscations, t))
            .collect()
    });
    let mut uninitialized_inherited_names: HashSet<String> = HashSet::new();
    if !inputs.is_static {
        collect_uninitialized_inherited_names(
            inputs.abc,
            inputs.constants,
            inputs.used_deobfuscations,
            class_index,
            &*outputs.assigned,
            &mut uninitialized_inherited_names,
        );
    }
    PromotePrep {
        init_classes: init_class_names,
        activation: activation_names,
        uninitialized_inherited: uninitialized_inherited_names,
    }
}

/// Read-only inputs of the promotion helpers.
pub(super) struct PromoteWalkInputs<'a, S> {
    pub(super) constants: &'a Avm2ConstantPool,
    pub(super) used_deobfuscations: &'a HashSet<String, S>,
    pub(super) initializer_type: i32,
    pub(super) method_index: i32,
    pub(super) is_static: bool,
    pub(super) abc: &'a Rc<Abc>,
    pub(super) fully_qualified_names: &'a [DottedChain],
    pub(super) init_traits: &'a [Trait],
}

/// Mutable state of the promotion helpers.
pub(super) struct PromoteWalkOutputs<'a> {
    pub(super) list: &'a mut Vec<Stmt>,
    pub(super) assigned: &'a mut Vec<(TraitKey, AssignedValueIr)>,
    pub(super) script_local_initializers: &'a mut Vec<Stmt>,
    pub(super) init_class_names: Vec<(Option<String>, Vec<Trait>)>,
    pub(super) activation_names: Vec<String>,
    pub(super) uninitialized_inherited_names: HashSet<String>,
}

/// Global setslot script promotion; `true` when the
/// statement was promoted.
pub(super) fn promote_set_slot<S: std::hash::BuildHasher + Clone>(
    shared: &SharedContext,
    state: &RenderState,
    inputs: &PromoteWalkInputs<'_, S>,
    outputs: &mut PromoteWalkOutputs<'_>,
    i: usize,
) -> bool {
    // Global setslot script promotion.
    let set_slot_info = assign_parts(&outputs.list[i]).and_then(|(target, value, _)| {
        if let ExprKind::Slot {
            slot_object: Some(object),
            slot_index,
            ..
        } = &target.kind
        {
            Some((matches!(object.kind, ExprKind::Global), *slot_index, value))
        } else {
            None
        }
    });
    if let Some((is_global, slot_index, value)) = &set_slot_info
        && *is_global
        && inputs.initializer_type == TRAIT_SCRIPT_INITIALIZER
    {
        let mut promoted = false;
        for trait_ in inputs.init_traits {
            if is_slot_const_trait(trait_)
                && i32::try_from(trait_.slot_or_disp).unwrap_or(-1) == *slot_index
            {
                let key = TraitKey::of(trait_);
                if let Some(value) = value.clone()
                    && !has_assigned(outputs.assigned, &key)
                {
                    if matches!(value.kind, ExprKind::FunctionRef { .. }) {
                        let name = inputs.constants.multiname_get_name(
                            i32::try_from(trait_.name).unwrap_or(0),
                            inputs.used_deobfuscations,
                            inputs.fully_qualified_names,
                            true,
                            true,
                        );
                        if let Some(current) =
                            assign_parts(&outputs.list[i]).and_then(|(_, v, _)| v)
                            && let Some(renamed) =
                                rename_function_ref(&current, &name, inputs.abc, shared, state)
                        {
                            outputs.list[i] = with_value(&outputs.list[i], renamed);
                        }
                    }
                    let av = AssignedValueIr::new(
                        Some(outputs.list[i].clone()),
                        value,
                        inputs.initializer_type,
                        inputs.method_index,
                    );
                    put_assigned(outputs.assigned, key, av);
                    promoted = true;
                }
                break;
            }
        }
        return promoted;
    }
    false
}

/// Outcome of [`promote_prop`].
pub(super) enum PropOutcome {
    Advance,
    BreakLoop,
    Removed,
}

/// InitProperty/SetProperty promotion of one statement.
pub(super) fn promote_prop<S: std::hash::BuildHasher + Clone>(
    shared: &SharedContext,
    state: &RenderState,
    inputs: &PromoteWalkInputs<'_, S>,
    outputs: &mut PromoteWalkOutputs<'_>,
    i: usize,
) -> PropOutcome {
    let prop_info = assign_parts(&outputs.list[i])
        .filter(|(target, _, _)| matches!(target.kind, ExprKind::Member { .. }));
    let Some((target, value, _init)) = prop_info else {
        if !inputs.is_static {
            if inputs.initializer_type == TRAIT_INSTANCE_INITIALIZER
                && (is_set_local_stmt(&outputs.list[i])
                    || is_declaration_stmt(&outputs.list[i])
                    || is_store_new_activation(&outputs.list[i]))
            {
                return PropOutcome::Advance;
            }
            return PropOutcome::BreakLoop;
        }
        return PropOutcome::Advance;
    };
    let Some((key, is_own_class, trait_pos)) = promote_prop_key(inputs, outputs, &target) else {
        return PropOutcome::Advance;
    };
    let Some(mut value) = value else {
        return PropOutcome::Advance;
    };
    if has_assigned(outputs.assigned, &key) {
        return PropOutcome::Advance;
    }
    if !is_own_class && tree_has_method_local(&value) {
        outputs
            .script_local_initializers
            .push(outputs.list[i].clone());
        return PropOutcome::Advance;
    }
    if !inputs.is_static {
        let later_names: Vec<String> = inputs
            .init_traits
            .iter()
            .skip(trait_pos + 1)
            .filter(|t| t.name > 0)
            .map(|t| trait_name(inputs.constants, inputs.used_deobfuscations, t))
            .collect();
        let mut uninit_names = outputs.uninitialized_inherited_names.clone();
        collect_uninitialized_instance_slot_names(
            inputs.abc,
            inputs.constants,
            inputs.used_deobfuscations,
            inputs.init_traits,
            outputs.assigned,
            &mut uninit_names,
        );
        if tree_bails(
            &value,
            &later_names,
            &outputs.activation_names,
            &uninit_names,
        ) {
            return PropOutcome::Advance;
        }
    }
    if inputs.initializer_type == TRAIT_SCRIPT_INITIALIZER
        && is_own_class
        && matches!(value.kind, ExprKind::FunctionRef { .. })
    {
        let name = inputs.constants.multiname_get_name(
            i32::try_from(key.name_index).unwrap_or(0),
            inputs.used_deobfuscations,
            inputs.fully_qualified_names,
            true,
            true,
        );
        if let Some(renamed) = rename_function_ref(&value, &name, inputs.abc, shared, state) {
            value = renamed.clone();
            outputs.list[i] = with_value(&outputs.list[i], renamed);
        }
    }
    let command = if is_own_class {
        Some(outputs.list[i].clone())
    } else {
        None
    };
    let av = AssignedValueIr::new(command, value, inputs.initializer_type, inputs.method_index);
    put_assigned(outputs.assigned, key, av);
    if !inputs.is_static {
        outputs.list.remove(i);
        return PropOutcome::Removed;
    }
    PropOutcome::Advance
}

/// Trait key resolution of [`promote_prop`].
pub(super) fn promote_prop_key<S: std::hash::BuildHasher + Clone>(
    inputs: &PromoteWalkInputs<'_, S>,
    outputs: &PromoteWalkOutputs<'_>,
    target: &ExprRef,
) -> Option<(TraitKey, bool, usize)> {
    let prop_name: Option<String> = match &target.kind {
        ExprKind::Member { eval_name, .. } => eval_name.as_ref().map(ToString::to_string),
        _ => None,
    };
    let obj_name: Option<String> = match &target.kind {
        ExprKind::Member {
            base: Some(base), ..
        } => match &base.kind {
            ExprKind::Member {
                eval_name: Some(name),
                ..
            } => Some(name.to_string()),
            ExprKind::GetLex { raw, .. } => Some(raw.to_string()),
            _ => None,
        },
        _ => None,
    };
    prop_name.as_ref().and_then(|prop_name| {
        outputs
            .init_class_names
            .iter()
            .find_map(|(class_name, traits)| {
                if let Some(class_name) = class_name
                    && obj_name.as_ref() != Some(class_name)
                {
                    return None;
                }
                traits.iter().find_map(|trait_| {
                    if is_slot_const_trait(trait_)
                        && trait_name(inputs.constants, inputs.used_deobfuscations, trait_)
                            == *prop_name
                    {
                        let j = traits.iter().position(|t| t == trait_)?;
                        Some((TraitKey::of(trait_), class_name.is_none(), j))
                    } else {
                        None
                    }
                })
            })
    })
}

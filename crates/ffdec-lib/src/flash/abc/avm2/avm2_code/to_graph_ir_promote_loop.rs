// SPDX-License-Identifier: LGPL-3.0-or-later
//! Main promotion loop for the IR trait-initializer
//! promotion (`to_graph_ir_promote.rs` helpers,
//! `to_graph_ir_promote_scan.rs` scans).

use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::is_slot_const_trait;
use crate::flash::abc::types::assigned_value::AssignedValueIr;
use crate::flash::abc::types::convert_data::TraitKey;
use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_INSTANCE_INITIALIZER, TRAIT_SCRIPT_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::model::local_data::LocalData;
use crate::ir::{ExprKind, Stmt};

use super::to_graph_ir_promote::{
    assign_parts, put_assigned, rename_function_ref, trait_name, with_value,
};
use super::to_graph_ir_promote_scan::{
    collect_uninitialized_inherited_names, collect_uninitialized_instance_slot_names, has_assigned,
    is_declaration_stmt, is_set_local_stmt, is_store_new_activation, tree_bails,
    tree_has_method_local,
};

/// Arguments for [`promote_trait_initializers_ir`].
pub struct PromoteTraitInitializersIrArgs<
    'a1,
    'a2,
    'a3,
    'a4,
    'a5,
    'a6,
    'a7,
    'a8,
    'a9,
    'a10,
    'a11,
    S,
> {
    pub list: &'a1 mut Vec<Stmt>,
    pub constants: &'a2 Avm2ConstantPool,
    pub used_deobfuscations: &'a3 HashSet<String, S>,
    pub initializer_type: i32,
    pub method_index: i32,
    pub is_static: bool,
    pub class_index: i32,
    pub abc: &'a4 Rc<Abc>,
    pub body: Option<&'a5 MethodBody>,
    pub fully_qualified_names: &'a6 [DottedChain],
    pub init_traits: &'a7 [Trait],
    pub init_trait_classes: &'a8 [i32],
    pub assigned: &'a9 mut Vec<(TraitKey, AssignedValueIr)>,
    pub script_local_initializers: &'a10 mut Vec<Stmt>,
    pub ld: &'a11 LocalData,
}

/// Java promotion loop (`loopi:`) over IR statements.
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub fn promote_trait_initializers_ir<S: std::hash::BuildHasher + Clone>(
    args: PromoteTraitInitializersIrArgs<'_, '_, '_, '_, '_, '_, '_, '_, '_, '_, '_, S>,
) {
    let PromoteTraitInitializersIrArgs {
        list,
        constants,
        used_deobfuscations,
        initializer_type,
        method_index,
        is_static,
        class_index,
        abc,
        body,
        fully_qualified_names,
        init_traits,
        init_trait_classes,
        assigned,
        script_local_initializers,
        ld,
    } = args;
    // (class name, traits) pairs; `None` = own traits.
    let mut init_class_names: Vec<(Option<String>, Vec<Trait>)> = Vec::new();
    if initializer_type == TRAIT_SCRIPT_INITIALIZER {
        for c in init_trait_classes {
            if let (Some(instance), Some(class)) = (
                abc.instances.get(usize::try_from(*c).unwrap_or(usize::MAX)),
                abc.classes.get(usize::try_from(*c).unwrap_or(usize::MAX)),
            ) {
                let name = constants.multiname_get_name(
                    i32::try_from(instance.name).unwrap_or(-1),
                    used_deobfuscations,
                    &[],
                    true,
                    true,
                );
                init_class_names.push((Some(name), class.traits.clone()));
            }
        }
    }
    init_class_names.push((None, init_traits.to_vec()));

    let activation_names: Vec<String> = body.map_or_else(Vec::new, |body| {
        body.traits
            .iter()
            .filter(|t| t.name > 0)
            .map(|t| trait_name(constants, used_deobfuscations, t))
            .collect()
    });
    let mut uninitialized_inherited_names: HashSet<String> = HashSet::new();
    if !is_static {
        collect_uninitialized_inherited_names(
            abc,
            constants,
            used_deobfuscations,
            class_index,
            assigned,
            &mut uninitialized_inherited_names,
        );
    }

    let mut i = 0usize;
    while i < list.len() {
        // Global setslot script promotion.
        let set_slot_info = assign_parts(&list[i]).and_then(|(target, value, _)| {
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
            && initializer_type == TRAIT_SCRIPT_INITIALIZER
        {
            let mut promoted = false;
            for trait_ in init_traits {
                if is_slot_const_trait(trait_)
                    && i32::try_from(trait_.slot_or_disp).unwrap_or(-1) == *slot_index
                {
                    let key = TraitKey::of(trait_);
                    if let Some(value) = value.clone()
                        && !has_assigned(assigned, &key)
                    {
                        if matches!(value.kind, ExprKind::FunctionRef { .. }) {
                            let name = constants.multiname_get_name(
                                i32::try_from(trait_.name).unwrap_or(0),
                                used_deobfuscations,
                                fully_qualified_names,
                                true,
                                true,
                            );
                            if let Some(current) = assign_parts(&list[i]).and_then(|(_, v, _)| v)
                                && let Some(renamed) = rename_function_ref(&current, &name, abc, ld)
                            {
                                list[i] = with_value(&list[i], renamed);
                            }
                        }
                        let av = AssignedValueIr::new(
                            Some(list[i].clone()),
                            value,
                            initializer_type,
                            method_index,
                        );
                        put_assigned(assigned, key, av);
                        promoted = true;
                    }
                    break;
                }
            }
            if promoted {
                i += 1;
                continue;
            }
        }

        // InitProperty/SetProperty promotion.
        let prop_info = assign_parts(&list[i])
            .filter(|(target, _, _)| matches!(target.kind, ExprKind::Member { .. }));
        let Some((target, value, _init)) = prop_info else {
            if !is_static {
                if initializer_type == TRAIT_INSTANCE_INITIALIZER
                    && (is_set_local_stmt(&list[i])
                        || is_declaration_stmt(&list[i])
                        || is_store_new_activation(&list[i]))
                {
                    i += 1;
                    continue;
                }
                break;
            }
            i += 1;
            continue;
        };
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
        let key_opt = prop_name.as_ref().and_then(|prop_name| {
            init_class_names.iter().find_map(|(class_name, traits)| {
                if let Some(class_name) = class_name
                    && obj_name.as_ref() != Some(class_name)
                {
                    return None;
                }
                traits.iter().find_map(|trait_| {
                    if is_slot_const_trait(trait_)
                        && trait_name(constants, used_deobfuscations, trait_) == *prop_name
                    {
                        let j = traits.iter().position(|t| t == trait_)?;
                        Some((TraitKey::of(trait_), class_name.is_none(), j))
                    } else {
                        None
                    }
                })
            })
        });
        let Some((key, is_own_class, trait_pos)) = key_opt else {
            i += 1;
            continue;
        };
        let Some(mut value) = value else {
            i += 1;
            continue;
        };
        if has_assigned(assigned, &key) {
            i += 1;
            continue;
        }
        if !is_own_class && tree_has_method_local(&value) {
            script_local_initializers.push(list[i].clone());
            i += 1;
            continue;
        }
        if !is_static {
            let later_names: Vec<String> = init_traits
                .iter()
                .skip(trait_pos + 1)
                .filter(|t| t.name > 0)
                .map(|t| trait_name(constants, used_deobfuscations, t))
                .collect();
            let mut uninit_names = uninitialized_inherited_names.clone();
            collect_uninitialized_instance_slot_names(
                abc,
                constants,
                used_deobfuscations,
                init_traits,
                assigned,
                &mut uninit_names,
            );
            if tree_bails(&value, &later_names, &activation_names, &uninit_names) {
                i += 1;
                continue;
            }
        }
        if initializer_type == TRAIT_SCRIPT_INITIALIZER
            && is_own_class
            && matches!(value.kind, ExprKind::FunctionRef { .. })
        {
            let name = constants.multiname_get_name(
                i32::try_from(key.name_index).unwrap_or(0),
                used_deobfuscations,
                fully_qualified_names,
                true,
                true,
            );
            if let Some(renamed) = rename_function_ref(&value, &name, abc, ld) {
                value = renamed.clone();
                list[i] = with_value(&list[i], renamed);
            }
        }
        let command = if is_own_class {
            Some(list[i].clone())
        } else {
            None
        };
        let av = AssignedValueIr::new(command, value, initializer_type, method_index);
        put_assigned(assigned, key, av);
        if !is_static {
            list.remove(i);
            continue;
        }
        i += 1;
    }
}

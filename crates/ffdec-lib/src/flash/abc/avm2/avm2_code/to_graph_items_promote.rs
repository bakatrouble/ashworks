// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait-initializer promotion loop of
//! `AVM2Code.toGraphTargetItems` (layout split).

use std::collections::HashSet;

use abc::structured::{Abc, MethodBody, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::is_slot_const_trait;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::global_avm2_item::GlobalAvm2Item;
use crate::flash::abc::avm2::model::init_property_avm2_item::InitPropertyAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use crate::flash::abc::types::assigned_value::AssignedValue;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::helpers::graph_text_writer::{
    TRAIT_INSTANCE_INITIALIZER, TRAIT_SCRIPT_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_item::helpers::get_all_sub_items_recursively;

use super::to_graph_items_helpers::{
    collect_uninitialized_inherited_instance_slots, collect_uninitialized_instance_slots,
    is_method_local_item, refers_to_uninitialized_instance_slot,
};

/// Allocation-address key (Java identity).
fn item_addr(item: &dyn GraphTargetItem) -> usize {
    std::ptr::from_ref(item).cast::<()>() as usize
}

/// Java promotion loop (`loopi:`); pool-index matching (documented proxy).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::implicit_hasher,
    clippy::expect_used,
    reason = "faithful port of the Java promotion loop over its collected locals; standard-hasher sets like Java; value expect guards the is_none check above"
)]
pub fn promote_trait_initializers(
    list: &mut Vec<Box<dyn GraphTargetItem>>,
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String>,
    initializer_type: i32,
    method_index: i32,
    is_static: bool,
    class_index: i32,
    abc: &Abc,
    body: Option<&MethodBody>,
    fully_qualified_names: &[DottedChain],
    init_traits: &[Trait],
    init_trait_classes: &[i32],
    convert_data: &mut ConvertData,
    script_local_initializers: &mut HashSet<usize>,
) {
    // (classMultiname, traits) pairs; -1 = own traits.
    let mut init_class_multinames: Vec<(i32, Vec<Trait>)> = Vec::new();
    if initializer_type == TRAIT_SCRIPT_INITIALIZER {
        for c in init_trait_classes {
            if let (Some(instance), Some(class)) = (
                abc.instances.get(usize::try_from(*c).unwrap_or(usize::MAX)),
                abc.classes.get(usize::try_from(*c).unwrap_or(usize::MAX)),
            ) {
                init_class_multinames.push((
                    i32::try_from(instance.name).unwrap_or(-1),
                    class.traits.clone(),
                ));
            }
        }
    }
    init_class_multinames.push((-1, init_traits.to_vec()));

    let activation_multinames: Vec<i32> = body.map_or_else(Vec::new, |body| {
        body.traits
            .iter()
            .filter(|t| t.name > 0)
            .map(|t| i32::try_from(t.name).unwrap_or(0))
            .collect()
    });
    let (mut uninitialized_inherited, mut uninitialized_inherited_names) =
        (Vec::new(), HashSet::new());
    if !is_static {
        collect_uninitialized_inherited_instance_slots(
            abc,
            class_index,
            convert_data,
            &mut uninitialized_inherited,
            &mut uninitialized_inherited_names,
        );
    }

    let mut i = 0usize;
    while i < list.len() {
        // Global setslot script promotion.
        let set_slot_info = list[i]
            .as_any()
            .downcast_ref::<SetSlotAvm2Item>()
            .map(|ss| {
                (
                    ss.slot_object
                        .as_any()
                        .downcast_ref::<GlobalAvm2Item>()
                        .is_some(),
                    ss.slot_index,
                )
            });
        if let Some((is_global, slot_index)) = set_slot_info
            && is_global
            && initializer_type == TRAIT_SCRIPT_INITIALIZER
        {
            let mut promoted = false;
            for trait_ in init_traits {
                if is_slot_const_trait(trait_)
                    && i32::try_from(trait_.slot_or_disp).unwrap_or(-1) == slot_index
                {
                    let value = list[i]
                        .as_any()
                        .downcast_ref::<SetSlotAvm2Item>()
                        .and_then(|ss| ss.base().value.as_ref().map(|v| v.clone_box()));
                    let key = TraitKey::of(trait_);
                    if let Some(value) = value
                        && !convert_data.has_assigned_value(&key)
                    {
                        if value
                            .as_any()
                            .downcast_ref::<NewFunctionAvm2Item>()
                            .is_some()
                        {
                            let name = constants.multiname_get_name(
                                i32::try_from(trait_.name).unwrap_or(0),
                                used_deobfuscations,
                                fully_qualified_names,
                                true,
                                true,
                            );
                            if let Some(new_function) =
                                list[i].base_mut().value.as_mut().and_then(|v| {
                                    v.as_any_mut().downcast_mut::<NewFunctionAvm2Item>()
                                })
                            {
                                new_function.function_name = name;
                            }
                        }
                        let av = AssignedValue::new(
                            Some(list[i].clone_box()),
                            value,
                            initializer_type,
                            method_index,
                        );
                        convert_data.put_assigned_value(key, av);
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
        let init_prop_info = {
            let is_init = list[i].as_any().downcast_ref::<InitPropertyAvm2Item>();
            let is_set = list[i].as_any().downcast_ref::<SetPropertyAvm2Item>();
            if let Some(init) = is_init {
                Some((
                    init.property_name.multiname_index,
                    init.base().value.as_ref().map(|v| v.clone_box()),
                    init.object.clone_box(),
                ))
            } else if let Some(set) = is_set {
                let multiname_index = set
                    .property_name
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                    .map_or(0, |name| name.multiname_index);
                Some((
                    multiname_index,
                    set.base().value.as_ref().map(|v| v.clone_box()),
                    set.object.clone_box(),
                ))
            } else {
                None
            }
        };
        let Some((multiname_index, value, obj)) = init_prop_info else {
            if !is_static {
                if initializer_type == TRAIT_INSTANCE_INITIALIZER
                    && (list[i]
                        .as_any()
                        .downcast_ref::<SetLocalAvm2Item>()
                        .is_some()
                        || list[i]
                            .as_any()
                            .downcast_ref::<DeclarationAvm2Item>()
                            .is_some()
                        || list[i]
                            .as_any()
                            .downcast_ref::<StoreNewActivationAvm2Item>()
                            .is_some())
                {
                    i += 1;
                    continue;
                }
                break;
            }
            i += 1;
            continue;
        };
        let obj_multiname: Option<i32> = {
            if let Some(get_prop) = obj.as_any().downcast_ref::<GetPropertyAvm2Item>() {
                get_prop
                    .property_name
                    .as_any()
                    .downcast_ref::<FullMultinameAvm2Item>()
                    .map(|name| name.multiname_index)
            } else {
                obj.as_any()
                    .downcast_ref::<GetLexAvm2Item>()
                    .map(|get_lex| get_lex.multiname_index)
            }
        };
        let key_opt = init_class_multinames
            .iter()
            .find_map(|(class_multiname, traits)| {
                if *class_multiname != -1 && obj_multiname != Some(*class_multiname) {
                    return None;
                }
                traits.iter().find_map(|trait_| {
                    if is_slot_const_trait(trait_)
                        && i32::try_from(trait_.name).unwrap_or(-1) == multiname_index
                    {
                        let j = traits.iter().position(|t| t == trait_)?;
                        Some((TraitKey::of(trait_), *class_multiname, j))
                    } else {
                        None
                    }
                })
            });
        let Some((key, class_multiname, trait_pos)) = key_opt else {
            i += 1;
            continue;
        };
        if value.is_none() || convert_data.has_assigned_value(&key) {
            i += 1;
            continue;
        }
        let mut value_box = value.expect("checked above");
        if class_multiname != -1
            && (is_method_local_item(value_box.as_ref())
                || get_all_sub_items_recursively(value_box.as_ref())
                    .iter()
                    .any(|sub| is_method_local_item(sub.as_ref())))
        {
            script_local_initializers.insert(item_addr(list[i].as_ref()));
            i += 1;
            continue;
        }
        if !is_static {
            let mut sub_items = get_all_sub_items_recursively(value_box.as_ref());
            sub_items.push(value_box.clone_box());
            let later_multinames: Vec<i32> = init_traits
                .iter()
                .skip(trait_pos + 1)
                .filter(|t| t.name > 0)
                .map(|t| i32::try_from(t.name).unwrap_or(0))
                .collect();
            let (mut uninit_slots, mut uninit_names) = (Vec::new(), HashSet::new());
            collect_uninitialized_instance_slots(
                abc,
                init_traits,
                convert_data,
                &mut uninit_slots,
                &mut uninit_names,
            );
            uninit_slots.extend(uninitialized_inherited.iter().copied());
            uninit_names.extend(uninitialized_inherited_names.iter().copied());
            let mut bail = false;
            for sub in &sub_items {
                if let Some(get_prop) = sub.as_any().downcast_ref::<GetPropertyAvm2Item>() {
                    let multi_name = get_prop
                        .property_name
                        .as_any()
                        .downcast_ref::<FullMultinameAvm2Item>()
                        .map_or(0, |name| name.multiname_index);
                    if later_multinames.contains(&multi_name)
                        || activation_multinames.contains(&multi_name)
                        || refers_to_uninitialized_instance_slot(
                            abc,
                            multi_name,
                            &uninit_slots,
                            &uninit_names,
                        )
                        || get_prop
                            .object
                            .as_any()
                            .downcast_ref::<NewActivationAvm2Item>()
                            .is_some()
                    {
                        bail = true;
                        break;
                    }
                }
                if let Some(get_lex) = sub.as_any().downcast_ref::<GetLexAvm2Item>() {
                    let multi_name = get_lex.multiname_index;
                    if later_multinames.contains(&multi_name)
                        || activation_multinames.contains(&multi_name)
                        || refers_to_uninitialized_instance_slot(
                            abc,
                            multi_name,
                            &uninit_slots,
                            &uninit_names,
                        )
                    {
                        bail = true;
                        break;
                    }
                }
                if let Some(get_slot) = sub.as_any().downcast_ref::<GetSlotAvm2Item>()
                    && get_slot
                        .slot_object
                        .as_any()
                        .downcast_ref::<NewActivationAvm2Item>()
                        .is_some()
                {
                    bail = true;
                    break;
                }
                if sub.as_any().downcast_ref::<LocalRegAvm2Item>().is_some() {
                    bail = true;
                    break;
                }
            }
            if bail {
                i += 1;
                continue;
            }
        }
        if initializer_type == TRAIT_SCRIPT_INITIALIZER
            && class_multiname == -1
            && value_box
                .as_any()
                .downcast_ref::<NewFunctionAvm2Item>()
                .is_some()
        {
            let trait_name_index = i32::try_from(key.name_index).unwrap_or(0);
            let name = constants.multiname_get_name(
                trait_name_index,
                used_deobfuscations,
                fully_qualified_names,
                true,
                true,
            );
            if let Some(new_function) = value_box.as_any_mut().downcast_mut::<NewFunctionAvm2Item>()
            {
                new_function.function_name.clone_from(&name);
            }
            if let Some(new_function) = list[i]
                .base_mut()
                .value
                .as_mut()
                .and_then(|v| v.as_any_mut().downcast_mut::<NewFunctionAvm2Item>())
            {
                new_function.function_name = name;
            }
        }
        let command = if class_multiname == -1 {
            Some(list[i].clone_box())
        } else {
            None
        };
        let av = AssignedValue::new(
            command,
            value_box.clone_box(),
            initializer_type,
            method_index,
        );
        convert_data.put_assigned_value(key, av);
        if !is_static {
            list.remove(i);
            continue;
        }
        i += 1;
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Helpers for `AVM2Code.toGraphTargetItems`:
//! uninitialized-instance-slot collection (multiname
//! equality ports as pool-index / structural pool
//! equality — documented proxy), method-local item
//! test, and declaration type unification.
//! Unification reaches top-level items and block
//! subs (the port has no generic mutable traversal;
//! nested-expression setlocals keep their creation
//! types — documented limitation).

use std::collections::HashSet;

use abc::constant_pool::Multiname;
use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::instructions::ins_behavior::executing_helpers::is_slot_const_trait;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::dec_local_avm2_item::DecLocalAvm2Item;
use crate::flash::abc::avm2::model::inc_local_avm2_item::IncLocalAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::has_temp_index::temp_index_of;

/// String name index of a pool multiname (Java
/// `Multiname.name_index`; 0 for nameless variants).
fn multiname_name_index(multiname: &Multiname) -> u32 {
    match multiname {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name }
        | Multiname::RTQNameA { name }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. }
        | Multiname::TypeName { name, .. } => *name,
        Multiname::RTQNameL
        | Multiname::RTQNameLA
        | Multiname::MultinameL { .. }
        | Multiname::MultinameLA { .. } => 0,
    }
}

/// Java `isMethodLocalItem`.
#[must_use]
pub fn is_method_local_item(item: &dyn GraphTargetItem) -> bool {
    let any = item.as_any();
    any.downcast_ref::<LocalRegAvm2Item>().is_some()
        || any.downcast_ref::<SetLocalAvm2Item>().is_some()
        || any.downcast_ref::<IncLocalAvm2Item>().is_some()
        || any.downcast_ref::<DecLocalAvm2Item>().is_some()
        || any.downcast_ref::<NewActivationAvm2Item>().is_some()
        || temp_index_of(item).is_some()
}

/// Java `collectUninitializedInstanceSlots`
/// (multiname indices collected).
#[allow(
    clippy::implicit_hasher,
    reason = "callers pass the standard-HashSet registries (Java HashSet parity)"
)]
pub fn collect_uninitialized_instance_slots(
    abc: &Abc,
    traits: &[Trait],
    convert_data: &ConvertData,
    out_slots: &mut Vec<i32>,
    out_name_indices: &mut HashSet<i32>,
) {
    for trait_ in traits {
        if !is_slot_const_trait(trait_) {
            continue;
        }
        if convert_data.has_assigned_value(&TraitKey::of(trait_)) {
            continue;
        }
        if trait_.value_kind != 0 {
            continue;
        }
        if trait_.name > 0 {
            let name_index = i32::try_from(trait_.name).unwrap_or(0);
            out_slots.push(name_index);
            if let Some(multiname) = abc
                .pool
                .multinames
                .get(usize::try_from(trait_.name).unwrap_or(usize::MAX))
            {
                let inner = multiname_name_index(multiname);
                if inner > 0 {
                    out_name_indices.insert(i32::try_from(inner).unwrap_or(0));
                }
            }
        }
    }
}

/// Java `collectUninitializedInheritedInstanceSlots`
/// (same-ABC superclass walk).
#[allow(
    clippy::implicit_hasher,
    reason = "callers pass the standard-HashSet registries (Java HashSet parity)"
)]
pub fn collect_uninitialized_inherited_instance_slots(
    abc: &Abc,
    class_index: i32,
    convert_data: &ConvertData,
    out_slots: &mut Vec<i32>,
    out_name_indices: &mut HashSet<i32>,
) {
    if class_index < 0 || usize::try_from(class_index).unwrap_or(usize::MAX) >= abc.instances.len()
    {
        return;
    }
    let mut visited: HashSet<i32> = HashSet::new();
    let mut walk_class_index = class_index;
    loop {
        let walk_usize = usize::try_from(walk_class_index).unwrap_or(usize::MAX);
        if walk_class_index < 0
            || walk_usize >= abc.instances.len()
            || !visited.insert(walk_class_index)
        {
            break;
        }
        let instance = &abc.instances[walk_usize];
        if walk_class_index != class_index {
            collect_uninitialized_instance_slots(
                abc,
                &instance.traits,
                convert_data,
                out_slots,
                out_name_indices,
            );
        }
        if instance.super_name == 0 {
            break;
        }
        let super_multiname = abc
            .pool
            .multinames
            .get(usize::try_from(instance.super_name).unwrap_or(usize::MAX));
        let mut parent_class_index = -1;
        for (ci, candidate) in abc.instances.iter().enumerate() {
            let candidate_multiname = abc
                .pool
                .multinames
                .get(usize::try_from(candidate.name).unwrap_or(usize::MAX));
            if candidate_multiname.is_some() && candidate_multiname == super_multiname {
                parent_class_index = i32::try_from(ci).unwrap_or(-1);
                break;
            }
        }
        if parent_class_index < 0 {
            break;
        }
        walk_class_index = parent_class_index;
    }
}

/// Java `refersToUninitializedInstanceSlot`
/// (index-based; see module doc).
#[must_use]
#[allow(
    clippy::implicit_hasher,
    reason = "callers pass the standard-HashSet registries (Java HashSet parity)"
)]
pub fn refers_to_uninitialized_instance_slot(
    abc: &Abc,
    multiname_index: i32,
    uninitialized_slots: &[i32],
    uninitialized_name_indices: &HashSet<i32>,
) -> bool {
    if multiname_index <= 0 {
        return false;
    }
    if uninitialized_slots.contains(&multiname_index) {
        return true;
    }
    let Some(multiname) = abc
        .pool
        .multinames
        .get(usize::try_from(multiname_index).unwrap_or(usize::MAX))
    else {
        return false;
    };
    let name_index = multiname_name_index(multiname);
    name_index > 0 && uninitialized_name_indices.contains(&i32::try_from(name_index).unwrap_or(-1))
}

/// Java `uniteLocalsDeclarationTypes` (top-level and
/// block-sub reach; see module doc).
pub fn unite_locals_declaration_types(
    declared_regs: &[Option<Box<DeclarationAvm2Item>>],
    items: &mut [Box<dyn GraphTargetItem>],
) {
    for item in items {
        if let Some(set_local) = item.as_any_mut().downcast_mut::<SetLocalAvm2Item>() {
            let reg = set_local.reg_index;
            if reg >= 0
                && let Some(Some(decl)) =
                    declared_regs.get(usize::try_from(reg).unwrap_or(usize::MAX))
            {
                set_local.type_item = decl.type_item.as_ref().map(|t| t.clone_box());
            }
        }
        if let Some(get_local) = item.as_any_mut().downcast_mut::<LocalRegAvm2Item>() {
            let reg = get_local.reg_index;
            if reg >= 0
                && let Some(Some(decl)) =
                    declared_regs.get(usize::try_from(reg).unwrap_or(usize::MAX))
            {
                get_local.type_item = decl.type_item.as_ref().map(|t| t.clone_box());
            }
        }
        if crate::graph::block::is_block_item(item.as_ref())
            && let Some(subs) = crate::graph::block::block_subs_mut(item)
        {
            for sub in subs {
                unite_locals_declaration_types(declared_regs, sub);
            }
        }
    }
}

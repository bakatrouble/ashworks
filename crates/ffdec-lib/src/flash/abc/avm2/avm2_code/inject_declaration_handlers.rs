// SPDX-License-Identifier: LGPL-3.0-or-later
//! `injectDeclarations` sub-handlers split of
//! `inject_declarations` (Java inline blocks in
//! `AVM2Code.injectDeclarations`): for-in loop
//! objects and the set-property/set-slot
//! declaration creation. Clone limitations as in
//! the parent module doc.

use std::collections::HashSet;

use abc::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::instructions::ins_behavior::multiname_to_type::multiname_to_type;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::new_activation_avm2_item::NewActivationAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::type_item::TypeItem;

use super::declarations::{
    DeclarationList, Slot, handle_declare_reg_inner, set_declaration_on, slot_list_index_of,
};

/// Slot-scope stand-in (Java `new NewActivationAVM2Item(null, null)`).
pub(super) fn new_activation_boxed() -> Box<dyn GraphTargetItem> {
    Box::new(NewActivationAvm2Item::new(None, None))
}

/// Trait type as an item, unbounded on failure (Java
/// `AbcIndexing.multinameToType` result used directly).
pub(super) fn trait_type_item(
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String>,
    trait_: &Trait,
) -> Box<dyn GraphTargetItem> {
    let type_index = i32::try_from(trait_.type_or_target).unwrap_or(i32::MAX);
    multiname_to_type(constants, used_deobfuscations, type_index)
        .unwrap_or_else(TypeItem::unbounded_boxed)
}

/// ForIn/ForEachIn loop-variable declaration (Java
/// inline blocks): types the loop object register.
pub(super) fn handle_for_in_object(
    item: &mut Box<dyn GraphTargetItem>,
    minreg: i32,
    declared_registers: &mut Vec<Option<Box<DeclarationAvm2Item>>>,
) {
    let any = item.as_any_mut();
    if let Some(for_in) = any.downcast_mut::<ForInAvm2Item>() {
        declare_for_in_object(&mut for_in.expression.object, minreg, declared_registers);
    } else if let Some(for_each) = any.downcast_mut::<ForEachInAvm2Item>() {
        declare_for_in_object(&mut for_each.expression.object, minreg, declared_registers);
    }
}

fn declare_for_in_object(
    object: &mut Box<dyn GraphTargetItem>,
    minreg: i32,
    declared_registers: &mut Vec<Option<Box<DeclarationAvm2Item>>>,
) {
    let Some(local_reg) = object
        .as_any()
        .downcast_ref::<LocalRegAvm2Item>()
        .map(|item| item.reg_index)
    else {
        return;
    };
    let taken = std::mem::replace(
        object,
        Box::new(crate::graph::model::empty_command::EmptyCommand::new(None))
            as Box<dyn GraphTargetItem>,
    );
    let (result, _) = handle_declare_reg_inner(minreg, taken, declared_registers, local_reg);
    *object = result;
}

#[allow(
    clippy::too_many_arguments,
    clippy::expect_used,
    reason = "Java inline block over the shared injectDeclarations registries; the property index was just checked present"
)]
pub(super) fn handle_set_property_declaration(
    set_property: &SetPropertyAvm2Item,
    sub_item: &dyn GraphTargetItem,
    is_current: bool,
    index: usize,
    items: &mut Vec<Box<dyn GraphTargetItem>>,
    inserted: &mut usize,
    param_names: &[String],
    trait_entries: &[(String, Trait)],
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String>,
    declared_slots: &mut Vec<Slot>,
    declared_slots_dec: &mut DeclarationList,
    declared_properties: &mut Vec<String>,
    declared_props_dec: &mut DeclarationList,
) {
    if set_property
        .object
        .as_any()
        .downcast_ref::<FindPropertyAvm2Item>()
        .is_none()
    {
        return;
    }
    let Some(prop_name) = set_property
        .property_name
        .as_any()
        .downcast_ref::<FullMultinameAvm2Item>()
        .and_then(|item| item.resolved_multiname_name.clone())
    else {
        return;
    };
    if param_names.iter().any(|name| name == &prop_name) {
        return;
    }
    if declared_properties.iter().any(|name| name == &prop_name) {
        let idx = declared_properties
            .iter()
            .position(|name| name == &prop_name)
            .expect("declared property present");
        if is_current
            && let Some(live) = items[index]
                .as_any_mut()
                .downcast_mut::<SetPropertyAvm2Item>()
        {
            live.set_declaration(Some(Box::new((*declared_props_dec[idx]).clone())));
        }
        // Nested sub-items: the back-link lands on the
        // snapshot clone and is lost (documented).
    } else {
        let Some((_, tsc)) = trait_entries.iter().find(|(name, _)| name == &prop_name) else {
            return;
        };
        let type_item = trait_type_item(constants, used_deobfuscations, tsc);
        let mut sub_clone = sub_item.clone_box();
        let declaration0 =
            DeclarationAvm2Item::new(sub_clone.clone_box(), Some(type_item.clone_box()));
        set_declaration_on(sub_clone.as_mut(), &declaration0);
        let mut declaration = DeclarationAvm2Item::new(sub_clone, Some(type_item));
        declared_props_dec.push(Box::new(declaration.clone()));
        declared_properties.push(prop_name);
        declared_slots_dec.push(Box::new(declaration.clone()));
        declared_slots.push(Slot::new(
            new_activation_boxed(),
            i32::try_from(tsc.name).unwrap_or(i32::MAX),
        ));
        if is_current {
            items[index] = Box::new(declaration);
        } else {
            declaration.show_value = false;
            items.insert(index, Box::new(declaration));
            *inserted += 1;
        }
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "Java inline block over the shared injectDeclarations registries"
)]
pub(super) fn handle_set_slot_declaration(
    set_slot: &SetSlotAvm2Item,
    sub_item: &dyn GraphTargetItem,
    is_current: bool,
    index: usize,
    items: &mut Vec<Box<dyn GraphTargetItem>>,
    inserted: &mut usize,
    param_names: &[String],
    trait_entries: &[(String, Trait)],
    constants: &Avm2ConstantPool,
    used_deobfuscations: &HashSet<String>,
    declared_slots: &mut Vec<Slot>,
    declared_slots_dec: &mut DeclarationList,
    declared_properties: &mut Vec<String>,
    declared_props_dec: &mut DeclarationList,
) {
    if set_slot
        .scope
        .as_any()
        .downcast_ref::<NewActivationAvm2Item>()
        .is_none()
    {
        return;
    }
    let Some(slot_index) = set_slot.slot_name_index else {
        return;
    };
    let slot_property_name =
        constants.multiname_get_name(slot_index, used_deobfuscations, &[], true, false);
    if param_names.iter().any(|name| name == &slot_property_name) {
        return;
    }
    let slot = Slot::new(set_slot.scope.clone_box(), slot_index);
    let slot_index_in_list = slot_list_index_of(declared_slots, &slot_property_name, constants);
    if slot_index_in_list == -1 {
        let type_item = match trait_entries
            .iter()
            .find(|(name, _)| name == &slot_property_name)
        {
            Some((_, tsc)) => trait_type_item(constants, used_deobfuscations, tsc),
            None => TypeItem::unbounded_boxed(),
        };
        let mut sub_clone = sub_item.clone_box();
        let declaration0 =
            DeclarationAvm2Item::new(sub_clone.clone_box(), Some(type_item.clone_box()));
        set_declaration_on(sub_clone.as_mut(), &declaration0);
        let mut declaration = DeclarationAvm2Item::new(sub_clone, Some(type_item));
        declared_slots_dec.push(Box::new(declaration.clone()));
        declared_slots.push(slot);
        declared_props_dec.push(Box::new(declaration.clone()));
        declared_properties.push(slot_property_name);
        if is_current {
            items[index] = Box::new(declaration);
        } else {
            declaration.show_value = false;
            items.insert(index, Box::new(declaration));
            *inserted += 1;
        }
    } else {
        let idx = usize::try_from(slot_index_in_list).unwrap_or(0);
        if is_current
            && let Some(live) = items[index].as_any_mut().downcast_mut::<SetSlotAvm2Item>()
        {
            live.set_declaration(Some(Box::new((*declared_slots_dec[idx]).clone())));
        }
    }
}

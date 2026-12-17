// SPDX-License-Identifier: LGPL-3.0-or-later
//! Level-0 begin-declared scan split of
//! `inject_declarations` (Java `level == 0` head
//! block of `AVM2Code.injectDeclarations`).

use std::collections::HashSet;

use abc::structured::Trait;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::model::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::flash::abc::avm2::model::find_property_avm2_item::FindPropertyAvm2Item;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::get_lex_avm2_item::GetLexAvm2Item;
use crate::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::abc::avm2::model::store_new_activation_avm2_item::StoreNewActivationAvm2Item;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::graph_target_recursive_visitor_interface::GraphTargetRecursiveVisitorInterface;
use crate::graph::type_item::TypeItem;

use super::declarations::{DeclarationList, Slot};
use super::inject_declaration_handlers::{new_activation_boxed, trait_type_item};

/// Level-0 previous-reference detector (Java anonymous
/// visitor in `injectDeclarations`).
#[allow(
    clippy::struct_field_names,
    reason = "field mirrors the Java Reference<Boolean> hasPrevReference"
)]
struct PrevReference<'a> {
    constants: &'a Avm2ConstantPool,
    used_deobfuscations: &'a HashSet<String>,
    trait_names: &'a [String],
    param_names: &'a [String],
    begin_declared: &'a [String],
    has_prev_reference: bool,
}

impl GraphTargetRecursiveVisitorInterface for PrevReference<'_> {
    fn visit(&mut self, item: &dyn GraphTargetItem, _parent_stack: &[Box<dyn GraphTargetItem>]) {
        let any = item.as_any();
        let property_index: i32 = if let Some(prop) = any.downcast_ref::<GetPropertyAvm2Item>() {
            if prop
                .object
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_none()
            {
                return;
            }
            match prop
                .property_name
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
            {
                Some(name) => name.multiname_index,
                None => return,
            }
        } else if let Some(lex) = any.downcast_ref::<GetLexAvm2Item>() {
            lex.multiname_index
        } else {
            return;
        };
        let property_name = self.constants.multiname_get_name(
            property_index,
            self.used_deobfuscations,
            &[],
            true,
            true,
        );
        if self.trait_names.iter().any(|name| name == &property_name)
            && !self.param_names.iter().any(|name| name == &property_name)
            && !self
                .begin_declared
                .iter()
                .any(|name| name == &property_name)
        {
            self.has_prev_reference = true;
        }
    }
}

/// Level-0 begin-declared scan plus trait
/// pre-declarations (Java `level == 0` block at the
/// head of `injectDeclarations`).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    reason = "Java inline block over the shared injectDeclarations registries; the indexed loop mirrors Java over the mutating list"
)]
pub(super) fn begin_declarations(
    used_deobfuscations: &HashSet<String>,
    param_names: &[String],
    items: &mut Vec<Box<dyn GraphTargetItem>>,
    declared_slots: &mut Vec<Slot>,
    declared_slots_dec: &mut DeclarationList,
    declared_properties: &mut Vec<String>,
    declared_props_dec: &mut DeclarationList,
    constants: &Avm2ConstantPool,
    trait_entries: &[(String, Trait)],
    trait_names: &[String],
) {
    let mut begin_declared_slots_names: Vec<String> = Vec::new();
    for index in 0..items.len() {
        let item_any = items[index].as_any();
        let (prop_name_str, value): (String, Box<dyn GraphTargetItem>) = if item_any
            .downcast_ref::<StoreNewActivationAvm2Item>()
            .is_some()
        {
            // special case
            continue;
        } else if let Some(set_slot) = item_any.downcast_ref::<SetSlotAvm2Item>() {
            let Some(slot_index) = set_slot.slot_name_index else {
                break;
            };
            let Some(value_item) = set_slot.get_value() else {
                break;
            };
            (
                constants.multiname_get_name(slot_index, used_deobfuscations, &[], true, true),
                value_item.clone_box(),
            )
        } else if let Some(set_property) = item_any.downcast_ref::<SetPropertyAvm2Item>() {
            if set_property
                .object
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_none()
            {
                break;
            }
            let Some(prop_name) = set_property
                .property_name
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
            else {
                break;
            };
            let Some(value_item) = set_property.get_value() else {
                break;
            };
            (
                prop_name
                    .resolved_multiname_name
                    .clone()
                    .unwrap_or_default(),
                value_item.clone_box(),
            )
        } else {
            break;
        };

        let uncoerced = value.get_not_coerced();
        let mut detector = PrevReference {
            constants,
            used_deobfuscations,
            trait_names,
            param_names,
            begin_declared: &begin_declared_slots_names,
            has_prev_reference: false,
        };
        crate::graph::graph_target_item::helpers::visit_recursively_no_block(
            uncoerced.as_ref(),
            &mut detector,
        );
        if detector.has_prev_reference {
            break;
        }
        begin_declared_slots_names.push(prop_name_str);
    }

    let mut pos = 0usize;
    for trait_name in trait_names {
        if param_names.iter().any(|name| name == trait_name) {
            continue;
        }
        if begin_declared_slots_names
            .iter()
            .any(|name| name == trait_name)
        {
            continue;
        }
        let Some(tsc) = trait_entries
            .iter()
            .find(|(entry_name, _)| entry_name == trait_name)
            .map(|(_, trait_)| trait_)
        else {
            continue;
        };
        let slot = Slot::new(
            new_activation_boxed(),
            i32::try_from(tsc.name).unwrap_or(i32::MAX),
        );
        let type_item = trait_type_item(constants, used_deobfuscations, tsc);
        let get_lex = GetLexAvm2Item::new(
            None,
            None,
            slot.multiname_index,
            constants,
            Some(type_item.clone_box()),
            Some(TypeItem::unbounded_boxed()),
            false,
            used_deobfuscations,
        );
        let mut declaration =
            DeclarationAvm2Item::new(Box::new(get_lex), Some(type_item.clone_box()));
        declared_slots_dec.push(Box::new(declaration.clone()));
        declared_slots.push(slot);
        declaration.show_value = false;
        items.insert(pos, Box::new(declaration.clone()));
        pos += 1;
        declared_props_dec.push(Box::new(declaration));
        declared_properties.push(trait_name.clone());
    }
}

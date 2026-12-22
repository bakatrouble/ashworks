// SPDX-License-Identifier: LGPL-3.0-or-later
//! Second/third dispatch groups of
//! `DeclarationAVM2Item::tokens` (split of `mod.rs`
//! for the layout limit).

use crate::flash::abc::avm2::instructions::set_type_ins::handle_set_coerce;
use crate::flash::abc::avm2::model::avm2_item::local_reg_name;
use crate::flash::abc::avm2::model::full_multiname_avm2_item::FullMultinameAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::flash::abc::avm2::model::set_property_avm2_item::SetPropertyAvm2Item;
use crate::flash::abc::avm2::model::set_slot_avm2_item::SetSlotAvm2Item;
use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::unit_arena::must_rc;

use super::super::declaration_traits::declared_type_of;
use super::DeclarationAvm2Item;

impl DeclarationAvm2Item {
    pub(super) fn tokens_rest(&self, local_data: &LocalData) -> ItemTokens {
        let assignment_rc = must_rc(self.assignment);
        let assignment_any = assignment_rc.as_any();
        if let Some(set_local) = assignment_any.downcast_ref::<SetLocalAvm2Item>() {
            let local_name = local_reg_name(
                &local_data.local_reg_names,
                set_local.reg_index,
                &local_data.used_deobfuscations,
            );
            // Java DeclarationAVM2Item (:145-152).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(local_name.clone());
                src_data.declaration = true;
                src_data.reg_index = set_local.reg_index;
                src_data.declared_type = Some(declared_type_of(self.type_item));
            }
            let set_item = set_local;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                with_item(*type_item, |item| {
                    item.tokens_try_with(*type_item, local_data, "", false)
                })
                .unwrap_or_default()
                .render_as3()
            });
            let value_toks: String = (if self.show_value() {
                set_item.get_value().map(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    let value_toks_inner =
                        with_item(handle_set_coerce(value, self.type_item), |item| {
                            item.tokens_try_with(
                                handle_set_coerce(value, self.type_item),
                                local_data,
                                "",
                                false,
                            )
                        })
                        .map_or_default(|tokens| tokens.render_as3());
                    format!(" = {value_toks_inner}")
                })
            } else {
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!("var {local_name}:{type_toks}{value_toks}"));
        }
        if let Some(set_slot) = assignment_any.downcast_ref::<SetSlotAvm2Item>() {
            // Java DeclarationAVM2Item (:163-169).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(set_slot.get_name_as_str(local_data));
                src_data.declaration = true;
                src_data.declared_type = Some(declared_type_of(self.type_item));
            }
            let set_item = set_slot;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                with_item(*type_item, |item| {
                    item.tokens_try_with(*type_item, local_data, "", false)
                })
                .unwrap_or_default()
                .render_as3()
            });
            let value_toks: String = (if self.show_value() {
                set_item.get_value().map(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    let value_toks_inner =
                        with_item(handle_set_coerce(value, self.type_item), |item| {
                            item.tokens_try_with(
                                handle_set_coerce(value, self.type_item),
                                local_data,
                                "",
                                false,
                            )
                        })
                        .map_or_default(|tokens| tokens.render_as3());
                    format!(" = {value_toks_inner}")
                })
            } else {
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!(
                "var {}:{type_toks}{value_toks}",
                set_slot.name_tokens(local_data).render_as3()
            ));
        }
        self.tokens_tail(local_data)
    }

    pub(super) fn tokens_tail(&self, local_data: &LocalData) -> ItemTokens {
        let assignment_rc = must_rc(self.assignment);
        let assignment_any = assignment_rc.as_any();
        if let Some(set_property) = assignment_any.downcast_ref::<SetPropertyAvm2Item>() {
            let resolved_name = must_rc(set_property.property_name)
                .as_any()
                .downcast_ref::<FullMultinameAvm2Item>()
                .and_then(|item| item.resolved_multiname_name.clone());
            // Java DeclarationAVM2Item (:184-190): src-data
            // localName = resolvedMultinameName; printed via
            // printIdentifier (SWF None + cloned used set).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name.clone_from(&resolved_name);
                src_data.declaration = true;
                src_data.declared_type = Some(declared_type_of(self.type_item));
            }
            let mut used = local_data.used_deobfuscations.clone();
            let printed = print_identifier(
                None,
                &mut used,
                true,
                resolved_name.as_deref().unwrap_or(""),
                &[],
            );
            let set_item = set_property;
            let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
                with_item(*type_item, |item| {
                    item.tokens_try_with(*type_item, local_data, "", false)
                })
                .unwrap_or_default()
                .render_as3()
            });
            let value_toks: String = (if self.show_value() {
                set_item.get_value().map(|value| {
                    // Java: SetTypeIns.handleSetCoerce(val, type).
                    let value_toks_inner =
                        with_item(handle_set_coerce(value, self.type_item), |item| {
                            item.tokens_try_with(
                                handle_set_coerce(value, self.type_item),
                                local_data,
                                "",
                                false,
                            )
                        })
                        .map_or_default(|tokens| tokens.render_as3());
                    format!(" = {value_toks_inner}")
                })
            } else {
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!("var {printed}:{type_toks}{value_toks}"));
        }
        let assignment_toks = with_item(self.assignment, |item| {
            item.tokens_try_with(self.assignment, local_data, "", false)
                .render_as3()
        })
        .unwrap_or_default();
        let type_toks: String = self.type_item.as_ref().map_or_default(|type_item| {
            with_item(*type_item, |item| {
                item.tokens_try_with(*type_item, local_data, "", false)
            })
            .unwrap_or_default()
            .render_as3()
        });
        ItemTokens::literal_as3(&format!("var {assignment_toks}:{type_toks}"))
    }
}

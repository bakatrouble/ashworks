// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.SetTypeAVM2Item`
//! (Java interface; ported as a trait over the five
//! implementing set items, which also keep their
//! inherent accessors).

use ash_ast::as2::ast::BinaryOperator;

use super::clauses::declaration_avm2_item::DeclarationAvm2Item;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;
use crate::graph::item_enum::GraphItem;

/// Set-type assignment interface (Java
/// `SetTypeAVM2Item`).
pub trait SetTypeAvm2Item {
    /// Gets object (Java `getObject`).
    fn get_object(&self) -> ItemId;

    /// Gets value (Java `getValue`).
    fn get_value(&self) -> Option<ItemId>;

    /// Gets declaration (Java `getDeclaration`).
    fn get_declaration(&self) -> Option<&DeclarationAvm2Item>;

    /// Sets declaration (Java `setDeclaration`).
    fn set_declaration(&mut self, declaration: Option<Box<DeclarationAvm2Item>>);

    /// Gets compound value (Java `getCompoundValue`).
    fn get_compound_value(&self) -> Option<ItemRc>;

    /// Sets compound value (Java `setCompoundValue`).
    fn set_compound_value(&mut self, value: Option<ItemId>);

    /// Sets compound operator (Java
    /// `setCompoundOperator`).
    fn set_compound_operator(&mut self, operator: Option<BinaryOperator>);

    /// Gets compound operator (Java
    /// `getCompoundOperator`).
    fn get_compound_operator(&self) -> Option<BinaryOperator>;
}

/// Whether `item` is a set-type item (Java
/// `instanceof SetTypeAVM2Item`).
#[must_use]
pub fn is_set_type_item(item_id: ItemId) -> bool {
    with_item(item_id, is_set_type_item_inner).unwrap_or_default()
}

fn is_set_type_item_inner(item: &GraphItem) -> bool {
    item.as_item::<super::init_property_avm2_item::InitPropertyAvm2Item>()
        .is_some()
        || item
            .as_item::<super::set_local_avm2_item::SetLocalAvm2Item>()
            .is_some()
        || item
            .as_item::<super::set_property_avm2_item::SetPropertyAvm2Item>()
            .is_some()
        || item
            .as_item::<super::set_slot_avm2_item::SetSlotAvm2Item>()
            .is_some()
        || item
            .as_item::<super::set_super_avm2_item::SetSuperAvm2Item>()
            .is_some()
}

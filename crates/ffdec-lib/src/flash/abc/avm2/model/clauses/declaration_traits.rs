// SPDX-License-Identifier: LGPL-3.0-or-later
//! Declaration item helpers/trait impls split from
//! `declaration_avm2_item` for the layout limit.

use crate::graph::dotted_chain::DottedChain;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::avm2_item::{Avm2Item, Avm2ItemBase};

use super::declaration_avm2_item::DeclarationAvm2Item;

/// Whether a declared type is bounded (Java
/// `type != null && !type.equals(TypeItem.UNBOUNDED) &&
/// !type.equals(TypeItem.UNKNOWN)`).
pub(super) fn type_is_bounded(item: crate::graph::item_arena::ItemId) -> bool {
    crate::graph::item_arena::with_item(item, |item| {
        match item.as_any().downcast_ref::<TypeItem>() {
            None => true,
            Some(type_item) => {
                !type_item.type_eq(&TypeItem::unknown())
                    && !type_item.type_eq(&TypeItem::from_name(Some("*")))
            }
        }
    })
    .unwrap_or_default()
}

/// Declared type for src-data (Java
/// `(type instanceof TypeItem) ? ((TypeItem) type)
/// .fullTypeName: DottedChain.ALL`).
pub(super) fn declared_type_of(type_item: Option<crate::graph::item_arena::ItemId>) -> DottedChain {
    let found = type_item
        .and_then(|id| {
            crate::graph::item_arena::with_item(id, |item| {
                item.as_any()
                    .downcast_ref::<TypeItem>()
                    .map(|t| t.full_type_name.clone())
            })
        })
        .flatten();
    match found {
        Some(name) => name,
        None => DottedChain::all(),
    }
}

impl Avm2Item for DeclarationAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for DeclarationAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

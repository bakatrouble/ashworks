// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.DeclarationAVM2Item`
//! (`toSource` has no Java counterpart here. The
//! `HighlightData` source-info assignments landed
//! in 6e-103 over `TargetBase.src_data`; the
//! `SetTypeIns.handleSetCoerce` value wrapping
//! landed in 6e-106. Branch declaredType timing
//! mirrors Java DeclarationAVM2Item.java:104-212
//! and value/fallback prints go through the span
//! funnel.)

mod copy_impl;
mod tokens_dispatch;
use std::any::Any;

use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemArena, ItemId};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::avm2_item::{Avm2ItemBase, local_reg_name};

use super::declaration_traits::{declared_type_of, type_is_bounded};
use crate::flash::abc::avm2::model::get_slot_avm2_item::GetSlotAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

const TYPE_IS_NULL_FLAG: u8 = 1;
const TYPE_IS_UNDEFINED_FLAG: u8 = 1 << 1;
const TYPE_IS_NUMERIC_DEFAULT_FLAG: u8 = 1 << 2;
const SHOW_VALUE_FLAG: u8 = 1 << 3;

/// Declaration item (Java `DeclarationAVM2Item`).
#[derive(Debug)]
pub struct DeclarationAvm2Item {
    pub(super) avm2: Avm2ItemBase,
    /// Assignment (Java `assignment`).
    pub assignment: ItemId,
    /// Declared type (Java `type`; nullable in Java).
    pub type_item: Option<ItemId>,
    /// Flag bits: type-is-null / type-is-undefined /
    /// type-is-numeric-default / show-value (see the
    /// `*_FLAG` consts above).
    pub(super) flags: u8,
}

impl DeclarationAvm2Item {
    /// Type-is-null flag (Java `typeIsNull`).
    #[must_use]
    pub const fn type_is_null(&self) -> bool {
        self.flags & TYPE_IS_NULL_FLAG != 0
    }

    /// Sets the type-is-null flag.
    pub fn set_type_is_null(&mut self, on: bool) {
        if on {
            self.flags |= TYPE_IS_NULL_FLAG;
        } else {
            self.flags &= !TYPE_IS_NULL_FLAG;
        }
    }

    /// Type-is-undefined flag (Java `typeIsUndefined`).
    #[must_use]
    pub const fn type_is_undefined(&self) -> bool {
        self.flags & TYPE_IS_UNDEFINED_FLAG != 0
    }

    /// Sets the type-is-undefined flag.
    pub fn set_type_is_undefined(&mut self, on: bool) {
        if on {
            self.flags |= TYPE_IS_UNDEFINED_FLAG;
        } else {
            self.flags &= !TYPE_IS_UNDEFINED_FLAG;
        }
    }

    /// Type-is-numeric-default flag (Java
    /// `typeIsNumericDefault`).
    #[must_use]
    pub const fn type_is_numeric_default(&self) -> bool {
        self.flags & TYPE_IS_NUMERIC_DEFAULT_FLAG != 0
    }

    /// Sets the type-is-numeric-default flag.
    pub fn set_type_is_numeric_default(&mut self, on: bool) {
        if on {
            self.flags |= TYPE_IS_NUMERIC_DEFAULT_FLAG;
        } else {
            self.flags &= !TYPE_IS_NUMERIC_DEFAULT_FLAG;
        }
    }

    /// Show-value flag (Java `showValue`).
    #[must_use]
    pub const fn show_value(&self) -> bool {
        self.flags & SHOW_VALUE_FLAG != 0
    }

    /// Sets the show-value flag.
    pub fn set_show_value(&mut self, on: bool) {
        if on {
            self.flags |= SHOW_VALUE_FLAG;
        } else {
            self.flags &= !SHOW_VALUE_FLAG;
        }
    }
}

impl GraphTargetItem for DeclarationAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(type_item) = self.type_item {
            visitor.visit(type_item);
        }
        visitor.visit(self.assignment);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let assignment_rc = must_rc(self.assignment);
        let assignment_any = assignment_rc.as_any();
        if let Some(local_reg) = assignment_any.downcast_ref::<LocalRegAvm2Item>() {
            let local_name = local_reg_name(
                &local_data.local_reg_names,
                local_reg.reg_index,
                &local_data.used_deobfuscations,
            );
            // Java DeclarationAVM2Item (:108-120).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(local_name.clone());
                src_data.declaration = true;
                src_data.reg_index = local_reg.reg_index;
            }
            let type_toks: String = (if let Some(type_item) = &self.type_item
                && type_is_bounded(*type_item)
            {
                self.base().src_data_mut().declared_type = Some(declared_type_of(Some(*type_item)));
                Some(format!(
                    ":{}",
                    with_item(*type_item, |item| item
                        .tokens_try_with(*type_item, local_data, "", false))
                    .unwrap_or_default()
                    .render_as3()
                ))
            } else {
                self.base().src_data_mut().declared_type = Some(DottedChain::all());
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!("var {local_name}{type_toks}"));
        }
        if let Some(get_slot) = assignment_any.downcast_ref::<GetSlotAvm2Item>() {
            // Java DeclarationAVM2Item (:127-133).
            {
                let mut src_data = self.base().src_data_mut();
                src_data.local_name = Some(get_slot.get_name_as_str(local_data));
                src_data.declaration = true;
            }
            let type_toks: String = (if let Some(type_item) = &self.type_item
                && type_is_bounded(*type_item)
            {
                self.base().src_data_mut().declared_type = Some(declared_type_of(Some(*type_item)));
                Some(format!(
                    ":{}",
                    with_item(*type_item, |item| item
                        .tokens_try_with(*type_item, local_data, "", false))
                    .unwrap_or_default()
                    .render_as3()
                ))
            } else {
                self.base().src_data_mut().declared_type = Some(DottedChain::all());
                None
            })
            .unwrap_or_default();
            return ItemTokens::literal_as3(&format!(
                "var {}{type_toks}",
                get_slot.name_tokens(local_data).render_as3()
            ));
        }
        self.tokens_rest(local_data)
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
            None => TypeItem::unbounded_boxed(),
        }
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<DeclarationAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.assignment, other_item.assignment)
                    && match (&self.type_item, &other_item.type_item) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(*a, *b),
                        _ => false,
                    }
            })
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

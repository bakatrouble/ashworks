// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.GetSlotAVM2Item`.
//!
//! Mapping: Java `slotName` holds an FFDec `Multiname`
//! object; the port stores its pool index
//! (`slot_name_index`, `None` for Java null) and
//! resolves through the constant-pool adapter. The
//! src-data `localName` assignment is not ported (same
//! as `LocalRegAVM2Item`); a missing `constantsAvm2`
//! (Java NPE) yields an empty name.

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};

/// Get-slot item (Java `GetSlotAVM2Item`).
#[derive(Debug)]
pub struct GetSlotAvm2Item {
    avm2: Avm2ItemBase,
    /// Slot multiname pool index (Java `slotName`;
    /// `None` for Java null).
    pub slot_name_index: Option<i32>,
    /// Scope (Java `scope`).
    pub scope: crate::graph::item_arena::ItemId,
    /// Slot object (Java `slotObject`).
    pub slot_object: crate::graph::item_arena::ItemId,
    /// Slot index (Java `slotIndex`).
    pub slot_index: i32,
    /// Slot type (Java `slotType`).
    pub slot_type: Option<crate::graph::item_arena::ItemId>,
}

impl GetSlotAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            slot_name_index: self.slot_name_index,
            scope: arena.copy_subtree(self.scope),
            slot_object: arena.copy_subtree(self.slot_object),
            slot_index: self.slot_index,
            slot_type: self.slot_type.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl GetSlotAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            slot_name_index: self.slot_name_index,
            scope: self.scope,
            slot_object: self.slot_object,
            slot_index: self.slot_index,
            slot_type: self.slot_type,
        }
    }
}

impl GetSlotAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        scope: crate::graph::item_arena::ItemId,
        slot_object: crate::graph::item_arena::ItemId,
        slot_index: i32,
        slot_name_index: Option<i32>,
        slot_type: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            slot_name_index,
            scope,
            slot_object,
            slot_index,
            slot_type,
        }
    }

    /// Slot name as string (Java `getNameAsStr`).
    #[must_use]
    pub fn get_name_as_str(&self, local_data: &LocalData) -> String {
        match self.slot_name_index {
            None => {
                let object = crate::graph::item_arena::with_item(self.slot_object, |item| {
                    item.tokens(local_data).render_as3()
                })
                .unwrap_or_default();
                format!("{object}.§§slot[{}]", self.slot_index)
            }
            Some(index) => match &local_data.constants_avm2 {
                Some(constants) => constants.multiname_get_name(
                    index,
                    &local_data.used_deobfuscations,
                    &local_data.fully_qualified_names,
                    false,
                    true,
                ),
                None => String::new(),
            },
        }
    }

    /// Slot name tokens (Java `getName`).
    #[must_use]
    pub fn name_tokens(&self, local_data: &LocalData) -> crate::graph::item_tokens::ItemTokens {
        crate::graph::item_tokens::ItemTokens::literal_as3(&self.get_name_as_str(local_data))
    }

    /// Java `hashCode()` (`67`-based over scope and slot
    /// index; scope hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 3;
        hash =
            67 * hash + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.scope)));
        hash = 67 * hash + self.slot_index;
        hash
    }
}

impl GraphTargetItem for GetSlotAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope);
        visitor.visit(self.slot_object);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = self.get_name_as_str(local_data);
        // Java GetSlotAVM2Item.appendTo (:88):
        // getSrcData().localName = name.
        self.base().src_data_mut().local_name = Some(name.clone());
        ItemTokens::literal_as3(&name)
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match &self.slot_type {
            Some(slot_type) => *slot_type,
            None => crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed()),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<GetSlotAvm2Item>()
            .is_some_and(|other_item| {
                self.slot_index == other_item.slot_index
                    && objects_value_equals(self.scope, other_item.scope)
            })
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for GetSlotAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for GetSlotAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

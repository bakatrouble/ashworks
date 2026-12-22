// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.IncLocalAVM2Item`
//! (no `toSource` in Java; register naming uses the
//! documented `localRegName` stand-ins).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_POSTFIX, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, local_reg_name};

/// Increment-local item (Java `IncLocalAVM2Item`).
#[derive(Debug)]
pub struct IncLocalAvm2Item {
    avm2: Avm2ItemBase,
    /// Local register index (Java `regIndex`).
    pub reg_index: i32,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
}

impl IncLocalAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl IncLocalAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            type_item: self.type_item,
        }
    }
}

impl IncLocalAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        reg_index: i32,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_POSTFIX),
            reg_index,
            type_item,
        }
    }

    /// Java `hashCode()` (`59`-based over the register).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        59 * 7 + self.reg_index
    }
}

impl GraphTargetItem for IncLocalAvm2Item {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name = local_reg_name(
            &local_data.local_reg_names,
            self.reg_index,
            &local_data.used_deobfuscations,
        );
        ItemTokens::literal_as3(&format!("{name}++"))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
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
            .downcast_ref::<IncLocalAvm2Item>()
            .is_some_and(|other_item| other_item.reg_index == self.reg_index)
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

impl Avm2Item for IncLocalAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for IncLocalAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

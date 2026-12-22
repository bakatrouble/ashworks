// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.TemporaryRegisterMark`:
//! invisible mark item referencing a `TemporaryRegister`.

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use super::temporary_register::TemporaryRegister;

/// Temporary register mark (Java
/// `TemporaryRegisterMark`).
#[derive(Debug)]
pub struct TemporaryRegisterMark {
    action_item: ActionItemBase,
    /// Referenced temporary register (Java `tempReg`).
    pub temp_reg: TemporaryRegister,
}

impl TemporaryRegisterMark {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            temp_reg: self.temp_reg.arena_copy_mapped(arena),
        }
    }
}

impl TemporaryRegisterMark {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            temp_reg: self.temp_reg.arena_copy(),
        }
    }
}

impl TemporaryRegisterMark {
    /// Constructs the mark (Java constructor).
    #[must_use]
    pub fn new(temp_reg: TemporaryRegister) -> Self {
        Self {
            action_item: ActionItemBase::new(),
            temp_reg,
        }
    }
}

impl GraphTargetItem for TemporaryRegisterMark {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn tokens(&self, _local_data: &LocalData) -> ItemTokens {
        let out = String::new();
        ItemTokens::literal_as2(&(out))
    }

    fn is_empty(&self) -> bool {
        true
    }

    fn needs_new_line(&self) -> bool {
        false
    }

    fn needs_semicolon(&self) -> bool {
        false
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

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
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

impl ActionItem for TemporaryRegisterMark {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TemporaryRegisterMark {
    fn is_simple_value(&self) -> bool {
        false
    }
}

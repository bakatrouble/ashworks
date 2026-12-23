// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.TemporaryRegisterMark`:
//! invisible mark item referencing a `TemporaryRegister`.

use crate::graph::graph_target_item::TargetBase;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use super::temporary_register::TemporaryRegister;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;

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
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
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

impl TemporaryRegisterMark {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn tokens(_shared: &SharedContext, _state: &RenderState) -> ItemTokens {
        let out = String::new();
        ItemTokens::as2_expr(ItemTokens::as2_parsed(&(out)))
    }

    pub(crate) fn is_empty() -> bool {
        true
    }

    pub(crate) fn needs_semicolon() -> bool {
        false
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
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

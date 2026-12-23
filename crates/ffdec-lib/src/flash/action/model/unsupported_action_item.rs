// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.UnsupportedActionItem`.
//!
//! Documented deviation: the resource-bundle text
//! (`AppResources` key `decompilation.unsupported` =
//! "Unsupported by decompiler" in the default locale)
//! is inlined; locale selection is not ported.

use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::SourceId;

/// Unsupported placeholder (Java
/// `UnsupportedActionItem`).
#[derive(Debug)]
pub struct UnsupportedActionItem {
    action_item: ActionItemBase,
    /// Unsupported description (Java `value`).
    pub value: String,
}

impl UnsupportedActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            value: self.value.clone(),
        }
    }
}

impl UnsupportedActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            value: self.value.clone(),
        }
    }
}

impl UnsupportedActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        value: String,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            value,
        }
    }
}

impl UnsupportedActionItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    pub(crate) fn tokens(&self, _shared: &SharedContext, _state: &RenderState) -> ItemTokens {
        let value = &self.value;
        ItemTokens::as2_expr(ItemTokens::as2_parsed(&format!(
            "// Unsupported by decompiler:{value}"
        )))
    }

    pub(crate) fn has_side_effect() -> bool {
        true
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<UnsupportedActionItem>()
            .is_some_and(|other_item| self.value == other_item.value)
    }

    pub(crate) fn value_equals(&self, other: &ItemRc) -> bool {
        self.item_equals(other)
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for UnsupportedActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for UnsupportedActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

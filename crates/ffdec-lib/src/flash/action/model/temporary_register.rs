// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.TemporaryRegister`.
//!
//! Documented deviations: the Java `toString()` debug
//! form renders the wrapped value through the writer.

use std::any::Any;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

/// Temporary register wrapper (Java
/// `TemporaryRegister`).
#[derive(Debug)]
pub struct TemporaryRegister {
    action_item: ActionItemBase,
    reg_id: i32,
    /// Marked used (Java `used`).
    pub used: bool,
}

impl TemporaryRegister {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            reg_id: self.reg_id,
            used: self.used,
        }
    }
}

impl TemporaryRegister {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            reg_id: self.reg_id,
            used: self.used,
        }
    }
}

impl TemporaryRegister {
    /// Constructs the wrapper over a value (Java
    /// constructor: src/line/precedence taken from the
    /// value).
    #[must_use]
    pub fn new(reg_id: i32, value: crate::graph::item_arena::ItemId) -> Self {
        let action_item = ActionItemBase::with_value(
            crate::graph::item_arena::with_item(value, |item| item.get_src()).unwrap_or_default(),
            crate::graph::item_arena::with_item(value, |item| item.get_line_start_item())
                .unwrap_or_default(),
            crate::graph::item_arena::with_item(value, |item| item.get_precedence())
                .unwrap_or_default(),
            Some(value),
        );
        Self {
            action_item,
            reg_id,
            used: false,
        }
    }

    /// Register id (Java `getRegId`).
    #[must_use]
    pub const fn get_reg_id(&self) -> i32 {
        self.reg_id
    }

    /// Wrapped value (Java `value` field).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    pub fn value(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(
            self.action_item
                .base
                .value
                .expect("value set by constructor"),
        )
    }

    /// Wrapped value id (arena form of [`Self::value`]).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    pub fn value_id(&self) -> crate::graph::item_arena::ItemId {
        self.action_item
            .base
            .value
            .expect("value set by constructor")
    }

    /// Mutable wrapped value (Java field access).
    pub fn value_mut(&mut self) -> Option<crate::graph::item_arena::ItemId> {
        self.action_item.base.value_mut()
    }

    /// Debug form (Java `toString`).
    #[must_use]
    pub fn debug_string(&self, local_data: &LocalData) -> String {
        let text = self.value().tokens(local_data).render_as2();
        format!("temp reg {}:{text}", self.reg_id)
    }
}

impl GraphTargetItem for TemporaryRegister {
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

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        self.value().tokens(local_data)
    }

    fn get_result(&self) -> Option<EcmaValue> {
        self.value().get_result()
    }

    fn has_return_value(&self) -> bool {
        self.value().has_return_value()
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java default (base class) return type.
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

impl ActionItem for TemporaryRegister {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for TemporaryRegister {
    fn is_simple_value(&self) -> bool {
        false
    }
}

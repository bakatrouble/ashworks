// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.clauses.InterfaceActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `startClass`/`endClass` writer
//! hooks dropped (no plain-core equivalents).

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::super::action_item::{ActionItem, ActionItemBase, append_no_quotes_tokens};
use super::without_global;

/// Interface clause (Java `InterfaceActionItem`).
#[derive(Debug)]
pub struct InterfaceActionItem {
    action_item: ActionItemBase,
    /// Interface name item (Java `name`).
    pub name: crate::graph::item_arena::ItemId,
    /// Super-interface items (Java `superInterfaces`).
    pub super_interfaces: Vec<ItemId>,
}

impl InterfaceActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: arena.copy_subtree(self.name),
            super_interfaces: self
                .super_interfaces
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl InterfaceActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            name: self.name,
            super_interfaces: self.super_interfaces.clone(),
        }
    }
}

impl InterfaceActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(name: crate::graph::item_arena::ItemId, super_interfaces: Vec<ItemId>) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(None, None, NOPRECEDENCE),
            name,
            super_interfaces,
        }
    }
}

impl GraphTargetItem for InterfaceActionItem {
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
        visitor.visit(self.name);
        if let Some(arena) = current_arena() {
            let _arena = arena.borrow();
            for id in &self.super_interfaces {
                visitor.visit(*id);
            }
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let name_toks =
            append_no_quotes_tokens(&**crate::graph::unit_arena::must_rc(self.name), local_data)
                .render_as2();
        let extends_toks: String = if self.super_interfaces.is_empty() {
            String::new()
        } else {
            let items_toks: Vec<String> = self
                .super_interfaces
                .iter()
                .map(|id| {
                    let Some(arena) = current_arena() else {
                        return String::new();
                    };
                    let copy = arena.borrow_mut().copy_subtree(*id);
                    let stripped = without_global(copy);
                    append_no_quotes_tokens(
                        &**crate::graph::unit_arena::must_rc(stripped),
                        local_data,
                    )
                    .render_as2()
                })
                .collect();
            format!(" extends {}", items_toks.join(", "))
        };
        ItemTokens::literal_as2(&format!("interface {name_toks}{extends_toks} {{}}"))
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

impl ActionItem for InterfaceActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for InterfaceActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.WithAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::TargetBase;
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::graph_target_item::NOPRECEDENCE;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// With-statement item (Java `WithAVM2Item`).
#[derive(Debug)]
pub struct WithAvm2Item {
    avm2: Avm2ItemBase,
    /// Scope (Java `scope`).
    pub scope: ItemId,
    /// Body items (Java `items`).
    pub items: Vec<ItemId>,
    /// Subvariables (Java `subvariables`; held as
    /// generic items until the parser/script
    /// `AssignableAVM2Item` port).
    pub subvariables: Vec<ItemId>,
}

impl WithAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            scope: arena.copy_subtree(self.scope),
            items: self
                .items
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            subvariables: self
                .subvariables
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl WithAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            scope: self.scope,
            items: self.items.clone(),
            subvariables: self.subvariables.clone(),
        }
    }
}

impl WithAvm2Item {
    /// Constructs the item with body items (Java first
    /// constructor).
    #[must_use]
    pub fn new_with_items(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        scope: ItemId,
        items: Vec<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            scope,
            items,
            subvariables: Vec::new(),
        }
    }

    /// Constructs the item without body items (Java
    /// second constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        scope: ItemId,
    ) -> Self {
        Self::new_with_items(instruction, line_start_ins, scope, Vec::new())
    }

    /// Java `hashCode()` (`73`-based over scope and
    /// items; the list hash is Java's 31-fold).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let list_hash = self.items.iter().fold(1i32, |acc, item| {
            acc.wrapping_mul(31)
                .wrapping_add(super::avm2_item::objects_hash_code(Some(*item)))
        });
        let mut hash = 73 * 5 + super::avm2_item::objects_hash_code(Some(self.scope));
        hash = 73 * hash + list_hash;
        hash
    }
}

impl WithAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope);
        for item in &self.items {
            visitor.visit(*item);
        }
    }

    pub(crate) fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope);
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        // Java: formatting.spaceBeforeParenthesesWithParentheses
        // gates a space before "(" — shipped default
        // false (CodeFormatting), no plain-core hook.
        ItemTokens::as3_expr(ItemTokens::as3_parsed(&format!(
            "with({}) {{",
            with_item(self.scope, |item| item.tokens(shared, state))
                .unwrap_or_default()
                .render_as3()
        )))
    }

    pub(crate) fn handles_new_line() -> bool {
        true
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn needs_semicolon() -> bool {
        false
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other.as_item::<WithAvm2Item>().is_some_and(|other_item| {
            objects_value_equals(self.scope, other_item.scope)
                && self.items.len() == other_item.items.len()
                && self
                    .items
                    .iter()
                    .zip(other_item.items.iter())
                    .all(|(a, b)| objects_value_equals(*a, *b))
        })
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for WithAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for WithAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

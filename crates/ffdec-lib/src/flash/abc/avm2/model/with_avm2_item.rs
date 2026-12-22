//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.WithAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};

/// With-statement item (Java `WithAVM2Item`).
#[derive(Debug)]
pub struct WithAvm2Item {
    avm2: Avm2ItemBase,
    /// Scope (Java `scope`).
    pub scope: crate::graph::item_arena::ItemId,
    /// Body items (Java `items`).
    pub items: Vec<crate::graph::item_arena::ItemId>,
    /// Subvariables (Java `subvariables`; held as
    /// generic items until the parser/script
    /// `AssignableAVM2Item` port).
    pub subvariables: Vec<crate::graph::item_arena::ItemId>,
}

impl WithAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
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
        scope: crate::graph::item_arena::ItemId,
        items: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(
                instruction,
                line_start_ins,
                crate::graph::graph_target_item::NOPRECEDENCE,
            ),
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
        scope: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self::new_with_items(instruction, line_start_ins, scope, Vec::new())
    }

    /// Java `hashCode()` (`73`-based over scope and
    /// items; the list hash is Java's 31-fold).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let list_hash = self.items.iter().fold(1i32, |acc, item| {
            acc.wrapping_mul(31)
                .wrapping_add(super::avm2_item::objects_hash_code(Some(
                    &**crate::graph::unit_arena::must_rc(*item),
                )))
        });
        let mut hash = 73 * 5
            + super::avm2_item::objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(
                self.scope,
            )));
        hash = 73 * hash + list_hash;
        hash
    }
}

impl GraphTargetItem for WithAvm2Item {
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
        for item in &self.items {
            visitor.visit(*item);
        }
    }

    fn visit_children_no_block(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.scope);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Java: formatting.spaceBeforeParenthesesWithParentheses
        // gates a space before "(" — shipped default
        // false (CodeFormatting), no plain-core hook.
        ItemTokens::literal_as3(&format!(
            "with({}) {{",
            crate::graph::item_arena::with_item(self.scope, |item| item.tokens(local_data))
                .unwrap_or_default()
                .render_as3()
        ))
    }

    fn needs_new_line(&self) -> bool {
        false
    }

    fn handles_new_line(&self) -> bool {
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
        false
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<WithAvm2Item>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::objects_value_equals(self.scope, other_item.scope)
                    && self.items.len() == other_item.items.len()
                    && self
                        .items
                        .iter()
                        .zip(other_item.items.iter())
                        .all(|(a, b)| crate::graph::graph_target_item::objects_value_equals(*a, *b))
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

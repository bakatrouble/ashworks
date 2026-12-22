// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.PostDecrementAVM2Item`
//! (see `post_increment_avm2_item` for the shared notes).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_POSTFIX, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use crate::flash::abc::avm2::model::clauses::assignment_avm2_item::AssignmentAvm2Item;

/// Post-decrement item (Java `PostDecrementAVM2Item`).
#[derive(Debug)]
pub struct PostDecrementAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: crate::graph::item_arena::ItemId,
    /// Declared type (Java `type`).
    pub type_item: Option<crate::graph::item_arena::ItemId>,
}

impl PostDecrementAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl PostDecrementAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            type_item: self.type_item,
        }
    }
}

impl PostDecrementAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: crate::graph::item_arena::ItemId,
        type_item: Option<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_POSTFIX),
            object,
            type_item,
        }
    }

    /// The decremented object (Java `getObject`).
    #[must_use]
    pub fn get_object(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(self.object)
    }

    /// Java `hashCode()` (`67`-based over the object;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        67 * 3 + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.object)))
    }
}

impl GraphTargetItem for PostDecrementAvm2Item {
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
        visitor.visit(self.object);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::literal_as3(&format!(
            "{}--",
            crate::graph::item_arena::with_item(self.object, |item| item.tokens(local_data))
                .unwrap_or_default()
                .render_as3()
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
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
            .downcast_ref::<PostDecrementAvm2Item>()
            .is_some_and(|other_item| objects_value_equals(self.object, other_item.object))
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

impl Avm2Item for PostDecrementAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for PostDecrementAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl AssignmentAvm2Item for PostDecrementAvm2Item {
    fn get_object(&self) -> crate::graph::item_arena::ItemId {
        self.object
    }
}

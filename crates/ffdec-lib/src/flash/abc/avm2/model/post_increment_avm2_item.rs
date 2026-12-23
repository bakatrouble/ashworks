// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.PostIncrementAVM2Item`
//! (Java interface `AssignmentAVM2Item` from the clauses
//! slice ports as the inherent `get_object`; `toSource`
//! paths via `AssignableAVM2Item` deferred with the
//! parser/script slice).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_POSTFIX, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, UnOp};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use crate::flash::abc::avm2::model::clauses::assignment_avm2_item::AssignmentAvm2Item;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Post-increment item (Java `PostIncrementAVM2Item`).
#[derive(Debug)]
pub struct PostIncrementAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: ItemId,
    /// Declared type (Java `type`).
    pub type_item: Option<ItemId>,
}

impl PostIncrementAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl PostIncrementAvm2Item {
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

impl PostIncrementAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: ItemId,
        type_item: Option<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_POSTFIX),
            object,
            type_item,
        }
    }

    /// The incremented object (Java `getObject`).
    #[must_use]
    pub fn get_object(&self) -> ItemRc {
        must_rc(self.object)
    }

    /// Java `hashCode()` (`89`-based over the object;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        89 * 3 + objects_hash_code(Some(self.object))
    }
}

impl GraphTargetItem for PostIncrementAvm2Item {
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&self, self_id: ItemId) -> Option<ItemId> {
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
        let operand = with_item(self.object, |item| item.tokens(local_data)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Unary {
            op: UnOp::PostInc,
            operand: Box::new(operand),
        }))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        match &self.type_item {
            Some(type_item) => *type_item,
            None => TypeItem::unbounded_boxed(),
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<PostIncrementAvm2Item>()
            .is_some_and(|other_item| objects_value_equals(self.object, other_item.object))
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for PostIncrementAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for PostIncrementAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl AssignmentAvm2Item for PostIncrementAvm2Item {
    fn get_object(&self) -> ItemId {
        self.object
    }
}

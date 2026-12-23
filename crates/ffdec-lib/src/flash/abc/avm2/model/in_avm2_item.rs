//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.InAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ash_ast::as3::ast::{BinOp, Expr as As3Expr, ExprKind as As3ExprKind};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::graph_target_item::NOPRECEDENCE;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;

/// In operator item (model package) (Java `InAVM2Item`).
#[derive(Debug)]
pub struct InAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: ItemId,
    /// Collection (Java `collection`).
    pub collection: ItemId,
}

impl InAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            collection: arena.copy_subtree(self.collection),
        }
    }
}

impl InAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            collection: self.collection,
        }
    }
}

impl InAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: ItemId,
        collection: ItemId,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            object,
            collection,
        }
    }

    /// Java `hashCode()` (`89`-based over object, collection).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 89 * 3 + super::avm2_item::objects_hash_code(Some(self.object));
        hash = 89 * hash + super::avm2_item::objects_hash_code(Some(self.collection));
        hash
    }
}

impl GraphTargetItem for InAvm2Item {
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
        visitor.visit(self.collection);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let left = with_item(self.object, |item| item.tokens(local_data)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        let right = with_item(self.collection, |item| item.tokens(local_data)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Binary {
            op: BinOp::In,
            left: Box::new(left),
            right: Box::new(right),
        }))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::boolean()))
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<InAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && objects_value_equals(self.collection, other_item.collection)
            })
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for InAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for InAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

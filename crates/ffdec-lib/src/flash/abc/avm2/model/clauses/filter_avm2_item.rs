// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.clauses.FilterAVM2Item`
//! (`toSource` has no Java counterpart here; prints go
//! through the span funnel per Java `appendTo`,
//! FilterAVM2Item.java:65-70 (Boolean coerce
//! insertion itself landed in 6e-106).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, Selector, SelectorKind};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use crate::flash::abc::avm2::model::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// Filter item (Java `FilterAVM2Item`).
#[derive(Debug)]
pub struct FilterAvm2Item {
    avm2: Avm2ItemBase,
    /// Expression (Java `expression`).
    pub expression: ItemId,
    /// Collection (Java `collection`).
    pub collection: ItemId,
}

impl FilterAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            expression: arena.copy_subtree(self.expression),
            collection: arena.copy_subtree(self.collection),
        }
    }
}

impl FilterAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            expression: self.expression,
            collection: self.collection,
        }
    }
}

impl FilterAvm2Item {
    /// Constructs the item (Java constructor, parameter
    /// order preserved).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        collection: ItemId,
        expression: ItemId,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            expression,
            collection,
        }
    }
}

impl GraphTargetItem for FilterAvm2Item {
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
        visitor.visit(self.expression);
        visitor.visit(self.collection);
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let base = with_item(self.collection, |item| {
            item.tokens_try_with(self.collection, local_data, "", false)
        })
        .map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        // Java FilterAVM2Item: expression.toString(.., "Boolean", true).
        let predicate = with_item(self.expression, |item| {
            item.tokens_try_with(self.expression, local_data, "Boolean", true)
        })
        .map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Member {
            base: Box::new(base),
            selector: Selector::spanless(SelectorKind::Filter(vec![predicate])),
        }))
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<FilterAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.expression, other_item.expression)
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

impl Avm2Item for FilterAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for FilterAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

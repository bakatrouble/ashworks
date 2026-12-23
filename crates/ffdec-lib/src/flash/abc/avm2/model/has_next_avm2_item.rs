//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.HasNextAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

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

/// Has-next item (Java `HasNextAVM2Item`).
#[derive(Debug)]
pub struct HasNextAvm2Item {
    avm2: Avm2ItemBase,
    /// Index (Java `index`; nullable in Java).
    pub index: Option<ItemId>,
    /// Object (Java `obj`; nullable in Java).
    pub obj: Option<ItemId>,
}

impl HasNextAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: self.index.map(|id| arena.copy_subtree(id)),
            obj: self.obj.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl HasNextAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: self.index,
            obj: self.obj,
        }
    }
}

impl HasNextAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        index: Option<ItemId>,
        obj: Option<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            index,
            obj,
        }
    }

    /// Java `hashCode()` (`29`-based over index, object).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 29 * 5 + super::avm2_item::objects_hash_code(self.index);
        hash = 29 * hash + super::avm2_item::objects_hash_code(self.obj);
        hash
    }
}

impl GraphTargetItem for HasNextAvm2Item {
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
        if let Some(index) = self.index {
            visitor.visit(index);
        }
        if let Some(obj) = self.obj {
            visitor.visit(obj);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let obj = self
            .obj
            .and_then(|obj| with_item(obj, |item| item.tokens_try_with(obj, local_data, "", false)))
            .map_or_else(
                || As3Expr::spanless(As3ExprKind::Null),
                ItemTokens::expr_as3,
            );
        let index = self
            .index
            .and_then(|index| {
                with_item(index, |item| {
                    item.tokens_try_with(index, local_data, "", false)
                })
            })
            .map_or_else(
                || As3Expr::spanless(As3ExprKind::Null),
                ItemTokens::expr_as3,
            );
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::PseudoCall {
            name: "§§hasnext".to_string(),
            args: vec![obj, index],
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
            .downcast_ref::<HasNextAvm2Item>()
            .is_some_and(|other_item| {
                fn opt_eq(a: Option<ItemId>, b: Option<ItemId>) -> bool {
                    match (a, b) {
                        (None, None) => true,
                        (Some(x), Some(y)) => objects_value_equals(x, y),
                        _ => false,
                    }
                }
                opt_eq(self.index, other_item.index) && opt_eq(self.obj, other_item.obj)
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

impl Avm2Item for HasNextAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for HasNextAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

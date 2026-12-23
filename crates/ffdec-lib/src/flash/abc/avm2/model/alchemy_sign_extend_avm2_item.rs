//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.AlchemySignExtendAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};
use ash_ids::Symbol;

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::graph_target_item::PRECEDENCE_PRIMARY;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;

/// Alchemy sign-extend item (Java `AlchemySignExtendAVM2Item`).
#[derive(Debug)]
pub struct AlchemySignExtendAvm2Item {
    avm2: Avm2ItemBase,
    /// Size (Java `size`).
    pub size: i32,
}

impl AlchemySignExtendAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            size: self.size,
        }
    }
}

impl AlchemySignExtendAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            size: self.size,
        }
    }
}

impl AlchemySignExtendAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// becomes the base `value`).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: ItemId,
        size: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(value),
            ),
            size,
        }
    }

    /// The extended value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` (`31`-based over the size).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        31 * 7 + self.size
    }
}

impl GraphTargetItem for AlchemySignExtendAvm2Item {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let args: Vec<As3Expr> = self
            .get_value()
            .and_then(|__value_id| with_item(__value_id, |value| value.tokens(local_data)))
            .map(ItemTokens::expr_as3)
            .into_iter()
            .collect();
        let name = format!("si{}", self.size);
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Call {
            callee: Box::new(As3Expr::spanless(As3ExprKind::Ident(Symbol::intern(&name)))),
            args,
        }))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        alloc_current(Box::new(TypeItem::int()))
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<AlchemySignExtendAvm2Item>()
            .is_some_and(|other_item| {
                other_item.size == self.size
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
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

impl Avm2Item for AlchemySignExtendAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for AlchemySignExtendAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

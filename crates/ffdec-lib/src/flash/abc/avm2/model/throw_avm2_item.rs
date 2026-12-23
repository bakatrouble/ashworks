// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ThrowAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).
//! Java `equals` casts to `GraphTargetItem` (not the
//! concrete class) and compares the wrapped values —
//! preserved here: any item whose base value equals
//! this item's base value compares equal.

use std::any::Any;
use std::rc::Rc;

use ash_ast::as3::ast::{
    Expr as As3Expr, ExprKind as As3ExprKind, Stmt as As3Stmt, StmtKind as As3StmtKind,
};

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, TargetBase, objects_value_equals,
};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::exit_item::ExitItem;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// Throw item (Java `ThrowAVM2Item`).
#[derive(Debug)]
pub struct ThrowAvm2Item {
    avm2: Avm2ItemBase,
}

impl ThrowAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl ThrowAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl ThrowAvm2Item {
    /// Constructs the item (Java constructor; value in
    /// the base `value` field).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: Option<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(instruction, line_start_ins, NOPRECEDENCE, value),
        }
    }

    /// The thrown value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` = 3.
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        3
    }
}

impl GraphTargetItem for ThrowAvm2Item {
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
        let value_expr = self
            .get_value()
            .and_then(|value_id| with_item(value_id, |value| value.tokens(local_data)));
        let value_expr = value_expr.map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        ItemTokens::as3_stmt(As3Stmt::new(As3StmtKind::Throw(value_expr)))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn needs_semicolon(&self) -> bool {
        // Throw stmt fragments render their own `;`.
        false
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        match (self.get_value(), other.base().value) {
            (None, None) => true,
            (Some(a), Some(b)) => objects_value_equals(a, b),
            _ => false,
        }
    }

    fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for ThrowAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl ExitItem for ThrowAvm2Item {}

impl SimpleValue for ThrowAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

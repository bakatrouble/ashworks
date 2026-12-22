// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR-only stack value carrier (step-7 flip):
//! flipped print handlers push computation results
//! (ternar/short-circuit) onto the translate stack as
//! IR expressions; instruction handlers still consume
//! legacy boxes, so the value rides in a minimal item
//! whose `recorded_ir` is authoritative (production
//! conversion contexts honor it — see
//! `ir::convert::convert_expr`). Deleted with the
//! legacy stack in S4.

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;

/// Placeholder item carrying only recorded IR.
#[derive(Debug)]
pub struct IrOnlyItem {
    base: TargetBase,
    /// Recorded statements for statement-level items
    /// (step-7 flip bridge for AS2 container emission;
    /// honored by `ir::convert::stmt::convert_stmt`).
    pub recorded_stmts: Option<Vec<crate::ir::Stmt>>,
}

impl IrOnlyItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            recorded_stmts: self.recorded_stmts.clone(),
        }
    }
}

impl IrOnlyItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            recorded_stmts: self.recorded_stmts.clone(),
        }
    }
}

impl IrOnlyItem {
    /// Constructs an empty carrier (recorded IR is set
    /// by the pushing stack helper).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: TargetBase::new(None, None, None, PRECEDENCE_PRIMARY, None),
            recorded_stmts: None,
        }
    }

    /// Constructs a statement carrier (AS2 container
    /// emission bridge).
    #[must_use]
    pub fn new_stmts(stmts: Vec<crate::ir::Stmt>) -> Self {
        let mut item = Self::new();
        if let Some(crate::ir::Stmt::Expr(expr)) = stmts.first() {
            item.base.recorded_ir = Some(expr.clone());
        }
        item.recorded_stmts = Some(stmts);
        item
    }
}

impl Default for IrOnlyItem {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::graph::simple_value::SimpleValue for IrOnlyItem {
    fn is_simple_value(&self) -> bool {
        // Never renders as a simple legacy value; the
        // recorded IR decides downstream.
        false
    }
}

impl GraphTargetItem for IrOnlyItem {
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
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let acc = ItemTokens::empty(crate::graph::item_tokens::shared_is_as3(
            self.base().dialect.as_deref(),
            local_data,
        ));
        // IR-only carrier: never rendered on the legacy
        // path (converted before printing).
        acc
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(crate::graph::type_item::TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<IrOnlyItem>()
            .is_some_and(|other_item| other_item.base.recorded_ir == self.base.recorded_ir)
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

impl PartialEq for IrOnlyItem {
    fn eq(&self, other: &Self) -> bool {
        self.base.recorded_ir == other.base.recorded_ir
            && self.recorded_stmts == other.recorded_stmts
    }
}

impl Eq for IrOnlyItem {}

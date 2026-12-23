// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ReturnValueAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).
//! Java `equals` casts to `GraphTargetItem` (not the
//! concrete class) and compares the wrapped values —
//! preserved here: any item whose base value equals
//! this item's base value compares equal.

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase, objects_value_equals};
use ash_ast::as3::ast::{Stmt as As3Stmt, StmtKind as As3StmtKind};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::exit_item::ExitItem;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// Return-value item (Java `ReturnValueAVM2Item`).
#[derive(Debug)]
pub struct ReturnValueAvm2Item {
    avm2: Avm2ItemBase,
}

impl ReturnValueAvm2Item {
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

impl ReturnValueAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl ReturnValueAvm2Item {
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

    /// The returned value (Java base `value` field).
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

impl ReturnValueAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let expr = self
            .get_value()
            .and_then(|__value_id| with_item(__value_id, |value| value.tokens(shared, state)))
            .map(ItemTokens::expr_as3);
        ItemTokens::as3_stmt(As3Stmt::new(As3StmtKind::Return {
            expr,
            span: ash_ast::as3::Span::ZERO,
        }))
    }

    pub(crate) fn has_side_effect() -> bool {
        true
    }

    pub(crate) fn has_return_value() -> bool {
        false
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn needs_semicolon() -> bool {
        // Stmt fragments render their own `;`.
        false
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        match (self.get_value(), other.base().value) {
            (None, None) => true,
            (Some(a), Some(b)) => objects_value_equals(a, b),
            _ => false,
        }
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for ReturnValueAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl ExitItem for ReturnValueAvm2Item {}

impl SimpleValue for ReturnValueAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

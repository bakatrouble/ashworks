// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.IncLocalAVM2Item`
//! (no `toSource` in Java; register naming uses the
//! documented `localRegName` stand-ins).

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{PRECEDENCE_POSTFIX, TargetBase};
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, UnOp};
use ash_ids::Symbol;

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, local_reg_name};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;

/// Increment-local item (Java `IncLocalAVM2Item`).
#[derive(Debug)]
pub struct IncLocalAvm2Item {
    avm2: Avm2ItemBase,
    /// Local register index (Java `regIndex`).
    pub reg_index: i32,
    /// Declared type (Java `type`).
    pub type_item: Option<ItemId>,
}

impl IncLocalAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            type_item: self.type_item.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl IncLocalAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            reg_index: self.reg_index,
            type_item: self.type_item,
        }
    }
}

impl IncLocalAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        reg_index: i32,
        type_item: Option<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_POSTFIX),
            reg_index,
            type_item,
        }
    }

    /// Java `hashCode()` (`59`-based over the register).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        59 * 7 + self.reg_index
    }
}

impl IncLocalAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn tokens(&self, _shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let name = local_reg_name(
            &state.local_reg_names,
            self.reg_index,
            &state.used_deobfuscations,
        );
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Unary {
            op: UnOp::PostInc,
            operand: Box::new(As3Expr::spanless(As3ExprKind::Ident(Symbol::intern(&name)))),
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

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<IncLocalAvm2Item>()
            .is_some_and(|other_item| other_item.reg_index == self.reg_index)
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for IncLocalAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for IncLocalAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

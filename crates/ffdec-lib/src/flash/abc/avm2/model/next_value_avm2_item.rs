// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NextValueAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `spaceBeforeCallParenthesis` has no plain-core
//! writer equivalent and is dropped, as in prior items).

use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// Next-value item (Java `NextValueAVM2Item`).
#[derive(Debug)]
pub struct NextValueAvm2Item {
    avm2: Avm2ItemBase,
    /// Index (Java `index`).
    pub index: ItemId,
    /// Object (Java `obj`).
    pub obj: ItemId,
    /// Local register holding the result, when assigned
    /// (Java `localReg`).
    pub local_reg: Option<ItemId>,
}

impl NextValueAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: arena.copy_subtree(self.index),
            obj: arena.copy_subtree(self.obj),
            local_reg: self.local_reg.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl NextValueAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            index: self.index,
            obj: self.obj,
            local_reg: self.local_reg,
        }
    }
}

impl NextValueAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        index: ItemId,
        obj: ItemId,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, NOPRECEDENCE),
            index,
            obj,
            local_reg: None,
        }
    }

    /// Java `hashCode()` (`53`-based over index and obj;
    /// child hashes via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 53 * hash + objects_hash_code(Some(self.index));
        hash = 53 * hash + objects_hash_code(Some(self.obj));
        hash
    }
}

impl NextValueAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.index);
        visitor.visit(self.obj);
        if let Some(local_reg) = self.local_reg
            && local_reg != self.index
        {
            visitor.visit(local_reg);
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        if let Some(local_reg) = &self.local_reg {
            return with_item(*local_reg, |item| item.tokens(shared, state)).unwrap_or_default();
        }
        let index = with_item(self.index, |item| item.tokens(shared, state)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        let obj = with_item(self.obj, |item| item.tokens(shared, state)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::PseudoCall {
            name: "§§nextvalue".to_string(),
            args: vec![index, obj],
        }))
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<NextValueAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.index, other_item.index)
                    && objects_value_equals(self.obj, other_item.obj)
            })
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl Avm2Item for NextValueAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NextValueAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

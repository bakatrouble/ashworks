// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConstructSuperAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! the Java `object.toString()` comparison renders with
//! an empty `LocalData`, as the port helper does).

use std::rc::Rc;

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, Selector, SelectorKind};
use ash_ids::Symbol;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{PRECEDENCE_PRIMARY, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// Construct-super item (Java `ConstructSuperAVM2Item`).
#[derive(Debug)]
pub struct ConstructSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Object (Java `object`).
    pub object: ItemId,
    /// Arguments (Java `args`).
    pub args: Vec<ItemId>,
}

impl ConstructSuperAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: arena.copy_subtree(self.object),
            args: self.args.iter().map(|id| arena.copy_subtree(*id)).collect(),
        }
    }
}

impl ConstructSuperAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            object: self.object,
            args: self.args.clone(),
        }
    }
}

impl ConstructSuperAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: ItemId,
        args: Vec<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            object,
            args,
        }
    }

    /// Java `hashCode()` (`71`-based over object and
    /// args list hash; child hashes via
    /// `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 5;
        hash = 71 * hash + objects_hash_code(Some(self.object));
        let args_hash: i32 = self
            .args
            .iter()
            .fold(1, |acc, arg| 31 * acc + objects_hash_code(Some(*arg)));
        hash = 71 * hash + args_hash;
        hash
    }
}

impl ConstructSuperAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.object);
        for arg in &self.args {
            visitor.visit(*arg);
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let args: Vec<As3Expr> = self
            .args
            .iter()
            .map(|arg| {
                with_item(*arg, |item| item.tokens(shared, state)).map_or_else(
                    || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                    ItemTokens::expr_as3,
                )
            })
            .collect();
        let callee = if render_item_empty(self.object) == "this" {
            As3Expr::spanless(As3ExprKind::Super)
        } else {
            let object = with_item(self.object, |item| item.tokens(shared, state)).map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            );
            As3Expr::spanless(As3ExprKind::Member {
                base: Box::new(object),
                selector: Selector::spanless(SelectorKind::Name(Symbol::intern("super"))),
            })
        };
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Call {
            callee: Box::new(callee),
            args,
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
            .as_item::<ConstructSuperAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.object, other_item.object)
                    && self.args.len() == other_item.args.len()
                    && self
                        .args
                        .iter()
                        .zip(other_item.args.iter())
                        .all(|(arg, other_arg)| objects_value_equals(*arg, *other_arg))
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

impl Avm2Item for ConstructSuperAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ConstructSuperAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

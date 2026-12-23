// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CallSuperAVM2Item`
//! (no `toSource` in Java; the Java `receiver.toString()`
//! comparison renders with an empty `LocalData`, as the
//! port helper does).

use std::any::Any;
use std::rc::Rc;

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, Selector, SelectorKind};
use ash_ids::Symbol;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::find_property_avm2_item::FindPropertyAvm2Item;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Call-super item (Java `CallSuperAVM2Item`).
#[derive(Debug)]
pub struct CallSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Receiver (Java `receiver`).
    pub receiver: ItemId,
    /// Multiname (Java `multiname`).
    pub multiname: ItemId,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<ItemId>,
    /// Void-call flag (Java `isVoid`).
    pub is_void: bool,
}

impl CallSuperAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: arena.copy_subtree(self.receiver),
            multiname: arena.copy_subtree(self.multiname),
            arguments: self
                .arguments
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            is_void: self.is_void,
        }
    }
}

impl CallSuperAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: self.receiver,
            multiname: self.multiname,
            arguments: self.arguments.clone(),
            is_void: self.is_void,
        }
    }
}

impl CallSuperAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        is_void: bool,
        receiver: ItemId,
        multiname: ItemId,
        arguments: Vec<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            receiver,
            multiname,
            arguments,
            is_void,
        }
    }

    /// Java `hashCode()` (`53`-based over receiver,
    /// multiname, arguments list hash, void flag; child
    /// hashes via `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 53 * hash + objects_hash_code(Some(self.receiver));
        hash = 53 * hash + objects_hash_code(Some(self.multiname));
        let args_hash: i32 = self
            .arguments
            .iter()
            .fold(1, |acc, arg| 31 * acc + objects_hash_code(Some(*arg)));
        hash = 53 * hash + args_hash;
        hash = 53 * hash + i32::from(self.is_void);
        hash
    }
}

impl GraphTargetItem for CallSuperAvm2Item {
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
        visitor.visit(self.receiver);
        visitor.visit(self.multiname);
        for argument in &self.arguments {
            visitor.visit(*argument);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let receiver_is_find_prop = with_item(self.receiver, |item| {
            must_rc(item.get_through_duplicate(self.receiver))
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
        })
        .unwrap_or_default();
        let base = if render_item_empty(self.receiver) != "this" && !receiver_is_find_prop {
            let receiver = with_item(self.receiver, |item| item.tokens(local_data)).map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            );
            As3Expr::spanless(As3ExprKind::Member {
                base: Box::new(receiver),
                selector: Selector::spanless(SelectorKind::Name(Symbol::intern("super"))),
            })
        } else {
            As3Expr::spanless(As3ExprKind::Super)
        };
        let property = with_item(self.multiname, |item| item.tokens(local_data)).map_or_else(
            || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
            ItemTokens::expr_as3,
        );
        let selector = match property.kind {
            As3ExprKind::Ident(name) => SelectorKind::Name(name),
            As3ExprKind::Qualified(q) => SelectorKind::Qualified(q),
            other => SelectorKind::Computed(Box::new(As3Expr::spanless(other))),
        };
        let callee = As3Expr::spanless(As3ExprKind::Member {
            base: Box::new(base),
            selector: Selector::spanless(selector),
        });
        let args: Vec<As3Expr> = self
            .arguments
            .iter()
            .map(|argument| {
                with_item(*argument, |item| item.tokens(local_data)).map_or_else(
                    || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                    ItemTokens::expr_as3,
                )
            })
            .collect();
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Call {
            callee: Box::new(callee),
            args,
        }))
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
        true
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<CallSuperAvm2Item>()
            .is_some_and(|other_item| {
                self.is_void == other_item.is_void
                    && objects_value_equals(self.receiver, other_item.receiver)
                    && objects_value_equals(self.multiname, other_item.multiname)
                    && self.arguments.len() == other_item.arguments.len()
                    && self
                        .arguments
                        .iter()
                        .zip(other_item.arguments.iter())
                        .all(|(arg, other_arg)| objects_value_equals(*arg, *other_arg))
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

impl Avm2Item for CallSuperAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CallSuperAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

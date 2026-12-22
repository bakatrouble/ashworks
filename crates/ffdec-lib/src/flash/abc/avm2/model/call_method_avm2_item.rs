// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CallMethodAVM2Item`
//! (no `toSource` in Java; `spaceBeforeCallParenthesis`
//! / `allowWrapHere` have no plain-core writer
//! equivalents and are dropped).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::dotted_chain::java_string_hash;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::integer_value_avm2_item::IntegerValueAvm2Item;

/// Call-method item (Java `CallMethodAVM2Item`).
#[derive(Debug)]
pub struct CallMethodAvm2Item {
    avm2: Avm2ItemBase,
    /// Receiver (Java `receiver`).
    pub receiver: crate::graph::item_arena::ItemId,
    /// Method name (Java `methodName`).
    pub method_name: String,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<crate::graph::item_arena::ItemId>,
}

impl CallMethodAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: arena.copy_subtree(self.receiver),
            method_name: self.method_name.clone(),
            arguments: self
                .arguments
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
        }
    }
}

impl CallMethodAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            receiver: self.receiver,
            method_name: self.method_name.clone(),
            arguments: self.arguments.clone(),
        }
    }
}

impl CallMethodAvm2Item {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        receiver: crate::graph::item_arena::ItemId,
        method_name: String,
        arguments: Vec<crate::graph::item_arena::ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            receiver,
            method_name,
            arguments,
        }
    }

    /// Java `hashCode()` (`61`-based over receiver,
    /// method name, arguments list hash; child hashes
    /// via `objects_hash_code`, see `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 7;
        hash = 61 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.receiver)));
        hash = 61 * hash + java_string_hash(&self.method_name);
        let args_hash: i32 = self.arguments.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(*arg)))
        });
        hash = 61 * hash + args_hash;
        hash
    }
}

impl GraphTargetItem for CallMethodAvm2Item {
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
        &self.avm2.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.receiver);
        for argument in &self.arguments {
            visitor.visit(*argument);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let receiver_toks = crate::graph::item_arena::with_item(self.receiver, |item| {
            item.tokens(local_data).render_as3()
        })
        .unwrap_or_default();
        let receiver: String =
            if crate::graph::item_arena::with_item(self.receiver, |item| item.get_precedence())
                .unwrap_or_default()
                > PRECEDENCE_PRIMARY
                || crate::graph::unit_arena::must_rc(self.receiver)
                    .as_any()
                    .downcast_ref::<IntegerValueAvm2Item>()
                    .is_some()
            {
                format!("({receiver_toks})")
            } else {
                receiver_toks
            };
        let method_name = &self.method_name;
        let args_toks: Vec<String> = self
            .arguments
            .iter()
            .map(|argument| {
                crate::graph::item_arena::with_item(*argument, |item| {
                    item.tokens(local_data).render_as3()
                })
                .unwrap_or_default()
            })
            .collect();
        ItemTokens::literal_as3(&format!(
            "{receiver}.{method_name}({})",
            args_toks.join(",")
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java: TypeItem.UNBOUNDED (marked FIXME upstream).
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<CallMethodAvm2Item>()
            .is_some_and(|other_item| {
                self.method_name == other_item.method_name
                    && objects_value_equals(self.receiver, other_item.receiver)
                    && self.arguments.len() == other_item.arguments.len()
                    && self
                        .arguments
                        .iter()
                        .zip(other_item.arguments.iter())
                        .all(|(arg, other_arg)| objects_value_equals(*arg, *other_arg))
            })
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

impl Avm2Item for CallMethodAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CallMethodAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

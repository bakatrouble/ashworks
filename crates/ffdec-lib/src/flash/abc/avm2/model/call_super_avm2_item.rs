// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CallSuperAVM2Item`
//! (no `toSource` in Java; the Java `receiver.toString()`
//! comparison renders with an empty `LocalData`, as the
//! port helper does).

use std::any::Any;
use std::rc::Rc;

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

/// Call-super item (Java `CallSuperAVM2Item`).
#[derive(Debug)]
pub struct CallSuperAvm2Item {
    avm2: Avm2ItemBase,
    /// Receiver (Java `receiver`).
    pub receiver: crate::graph::item_arena::ItemId,
    /// Multiname (Java `multiname`).
    pub multiname: crate::graph::item_arena::ItemId,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<crate::graph::item_arena::ItemId>,
    /// Void-call flag (Java `isVoid`).
    pub is_void: bool,
}

impl CallSuperAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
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
        receiver: crate::graph::item_arena::ItemId,
        multiname: crate::graph::item_arena::ItemId,
        arguments: Vec<crate::graph::item_arena::ItemId>,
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
        hash = 53 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.receiver)));
        hash = 53 * hash
            + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.multiname)));
        let args_hash: i32 = self.arguments.iter().fold(1, |acc, arg| {
            31 * acc + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(*arg)))
        });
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
        visitor.visit(self.multiname);
        for argument in &self.arguments {
            visitor.visit(*argument);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let multiname_toks = crate::graph::item_arena::with_item(self.multiname, |item| {
            item.tokens(local_data).render_as3()
        })
        .unwrap_or_default();
        let receiver_is_find_prop = crate::graph::item_arena::with_item(self.receiver, |item| {
            crate::graph::unit_arena::must_rc(item.get_through_duplicate(self.receiver))
                .as_any()
                .downcast_ref::<FindPropertyAvm2Item>()
                .is_some()
        })
        .unwrap_or_default();
        let head: String = if render_item_empty(&**crate::graph::unit_arena::must_rc(self.receiver))
            != "this"
            && !receiver_is_find_prop
        {
            format!(
                "{}.super.{multiname_toks}",
                crate::graph::item_arena::with_item(self.receiver, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3()
            )
        } else {
            format!("super.{multiname_toks}")
        };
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
        ItemTokens::literal_as3(&format!("{head}({})", args_toks.join(",")))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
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

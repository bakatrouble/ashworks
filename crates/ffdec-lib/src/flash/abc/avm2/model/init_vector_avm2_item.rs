//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.InitVectorAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, TypeRef};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::flash::abc::avm2::parser::script::namespace_item::NamespaceItem;
use crate::graph::dotted_chain::DottedChain;
use crate::graph::graph_target_item::PRECEDENCE_PRIMARY;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::with_item;

/// Init-vector item (Java `InitVectorAVM2Item`).
#[derive(Debug)]
pub struct InitVectorAvm2Item {
    avm2: Avm2ItemBase,
    /// Subtype (Java `subtype`).
    pub subtype: ItemId,
    /// Arguments (Java `arguments`).
    pub arguments: Vec<ItemId>,
    /// Opened namespaces (Java `openedNamespaces`;
    /// only used by the deferred `toSource`).
    pub opened_namespaces: Vec<NamespaceItem>,
}

impl InitVectorAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            subtype: arena.copy_subtree(self.subtype),
            arguments: self
                .arguments
                .iter()
                .map(|id| arena.copy_subtree(*id))
                .collect(),
            opened_namespaces: self.opened_namespaces.clone(),
        }
    }
}

impl InitVectorAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            subtype: self.subtype,
            arguments: self.arguments.clone(),
            opened_namespaces: self.opened_namespaces.clone(),
        }
    }
}

impl InitVectorAvm2Item {
    /// `__AS3__.vec` chain (Java `VECTOR_PACKAGE`).
    #[must_use]
    pub fn vector_package() -> DottedChain {
        DottedChain::from_parts(&["__AS3__", "vec"])
    }

    /// `__AS3__.vec.Vector` chain (Java `VECTOR_FQN`).
    #[must_use]
    pub fn vector_fqn() -> DottedChain {
        DottedChain::from_parts(&["__AS3__", "vec", "Vector"])
    }

    /// `__AS3__.vec.Vector$int` chain (Java `VECTOR_INT`).
    #[must_use]
    pub fn vector_int() -> DottedChain {
        DottedChain::from_parts(&["__AS3__", "vec", "Vector$int"])
    }

    /// `__AS3__.vec.Vector$double` chain (Java
    /// `VECTOR_DOUBLE`).
    #[must_use]
    pub fn vector_double() -> DottedChain {
        DottedChain::from_parts(&["__AS3__", "vec", "Vector$double"])
    }

    /// `__AS3__.vec.Vector$uint` chain (Java `VECTOR_UINT`).
    #[must_use]
    pub fn vector_uint() -> DottedChain {
        DottedChain::from_parts(&["__AS3__", "vec", "Vector$uint"])
    }

    /// `__AS3__.vec.Vector$object` chain (Java
    /// `VECTOR_OBJECT`).
    #[must_use]
    pub fn vector_object() -> DottedChain {
        DottedChain::from_parts(&["__AS3__", "vec", "Vector$object"])
    }

    /// Constructs the item (Java first constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        subtype: ItemId,
        arguments: Vec<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(instruction, line_start_ins, PRECEDENCE_PRIMARY),
            subtype,
            arguments,
            opened_namespaces: Vec::new(),
        }
    }

    /// Constructs the item with opened namespaces
    /// (Java second constructor).
    #[must_use]
    pub fn new_with_opened_namespaces(
        subtype: ItemId,
        arguments: Vec<ItemId>,
        opened_namespaces: Vec<NamespaceItem>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new(None, None, PRECEDENCE_PRIMARY),
            subtype,
            arguments,
            opened_namespaces,
        }
    }

    /// Java `hashCode()` (`31`-based over subtype and
    /// arguments; the list hash is Java's 31-fold).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let list_hash = self.arguments.iter().fold(1i32, |acc, item| {
            acc.wrapping_mul(31)
                .wrapping_add(super::avm2_item::objects_hash_code(Some(*item)))
        });
        let mut hash = 31 * 5 + super::avm2_item::objects_hash_code(Some(self.subtype));
        hash = 31 * hash + list_hash;
        hash
    }
}

impl GraphTargetItem for InitVectorAvm2Item {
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
        visitor.visit(self.subtype);
        for argument in &self.arguments {
            visitor.visit(*argument);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let subtype_toks = with_item(self.subtype, |item| {
            item.tokens_try_with(self.subtype, local_data, "", false)
                .render_as3()
        })
        .unwrap_or_default();
        let args: Vec<As3Expr> = self
            .arguments
            .iter()
            .map(|argument| {
                with_item(*argument, |item| {
                    item.tokens_try_with(*argument, local_data, "", false)
                })
                .map_or_else(
                    || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                    ItemTokens::expr_as3,
                )
            })
            .collect();
        let ty = TypeRef::from_printed_spanless(&subtype_toks);
        let ty = if ty.printed() == subtype_toks {
            ty
        } else {
            TypeRef::raw_spanless(subtype_toks)
        };
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Vector { ty, items: args }))
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        alloc_current(Box::new(
            super::apply_type_avm2_item::ApplyTypeAvm2Item::new(
                None,
                None,
                alloc_current(Box::new(TypeItem::from_chain(Self::vector_fqn()))),
                vec![self.subtype],
            ),
        ))
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<InitVectorAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.subtype, other_item.subtype)
                    && self.arguments.len() == other_item.arguments.len()
                    && self
                        .arguments
                        .iter()
                        .zip(other_item.arguments.iter())
                        .all(|(a, b)| objects_value_equals(*a, *b))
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

impl Avm2Item for InitVectorAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for InitVectorAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

//! // SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.AlchemyStoreAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`).

use std::any::Any;
use std::rc::Rc;

use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};
use ash_ids::Symbol;

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::graph_target_item::PRECEDENCE_PRIMARY;
use crate::graph::graph_target_item::objects_value_equals;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::with_item;

/// Alchemy store item (Java `AlchemyStoreAVM2Item`).
#[derive(Debug)]
pub struct AlchemyStoreAvm2Item {
    avm2: Avm2ItemBase,
    /// Type name (Java `type`).
    pub type_name: String,
    /// Size (Java `size`).
    pub size: i32,
    /// Offset (Java `ofs`).
    pub ofs: ItemId,
}

impl AlchemyStoreAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_name: self.type_name.clone(),
            size: self.size,
            ofs: arena.copy_subtree(self.ofs),
        }
    }
}

impl AlchemyStoreAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_name: self.type_name.clone(),
            size: self.size,
            ofs: self.ofs,
        }
    }
}

impl AlchemyStoreAvm2Item {
    /// Constructs the item (Java constructor; the value
    /// becomes the base `value`).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: ItemId,
        ofs: ItemId,
        type_name: String,
        size: i32,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(value),
            ),
            type_name,
            size,
            ofs,
        }
    }

    /// The stored value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` (`97`-based over type, size,
    /// offset).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        let mut hash = 97 * 5 + super::string_avm2_item::java_string_hash(&self.type_name);
        hash = 97 * hash + self.size;
        hash = 97 * hash + super::avm2_item::objects_hash_code(Some(self.ofs));
        hash
    }
}

impl GraphTargetItem for AlchemyStoreAvm2Item {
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
        visitor.visit(self.ofs);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let mut type_size = format!("{}{}", self.type_name, self.size);
        if self.type_name == "f4" {
            type_size = "f32x4".to_string();
        }
        let mut args: Vec<As3Expr> = Vec::new();
        if let Some(value) = self
            .get_value()
            .and_then(|__value_id| with_item(__value_id, |value| value.tokens(local_data)))
        {
            args.push(value.expr_as3());
        }
        if let Some(ofs) = with_item(self.ofs, |item| item.tokens(local_data)) {
            args.push(ofs.expr_as3());
        }
        let name = format!("s{type_size}");
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Call {
            callee: Box::new(As3Expr::spanless(As3ExprKind::Ident(Symbol::intern(&name)))),
            args,
        }))
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<AlchemyStoreAvm2Item>()
            .is_some_and(|other_item| {
                other_item.size == self.size
                    && other_item.type_name == self.type_name
                    && objects_value_equals(self.ofs, other_item.ofs)
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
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

impl Avm2Item for AlchemyStoreAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for AlchemyStoreAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

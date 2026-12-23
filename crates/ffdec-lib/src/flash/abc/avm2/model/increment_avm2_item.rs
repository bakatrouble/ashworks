// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.IncrementAVM2Item`
//! (the dependency-set cycle guard of Java
//! `isCompileTime(Set)` has no port trait equivalent —
//! the port delegates to the wrapped value, as with
//! prior items).

use std::any::Any;
use std::rc::Rc;

use ash_ast::as3::ast::{BinOp, Expr as As3Expr, ExprKind as As3ExprKind};
use ash_ids::Symbol;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_ADDITIVE, TargetBase, objects_value_equals,
};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::alloc_current;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Increment-by-1 item (Java `IncrementAVM2Item`).
#[derive(Debug)]
pub struct IncrementAvm2Item {
    avm2: Avm2ItemBase,
}

impl IncrementAvm2Item {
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

impl IncrementAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
        }
    }
}

impl IncrementAvm2Item {
    /// Constructs the item (Java constructor; object in
    /// the base `value` field).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        object: Option<ItemId>,
    ) -> Self {
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_ADDITIVE,
                object,
            ),
        }
    }

    /// The incremented object (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// Whether the integer variant (`increment_i`) is in
    /// effect (Java `isInteger` via `IncrementIIns`).
    #[must_use]
    pub fn is_integer(&self) -> bool {
        self.instruction()
            .is_some_and(|instruction| instruction.definition.name == "increment_i")
    }

    /// Java `hashCode()` = 3.
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        3
    }
}

impl GraphTargetItem for IncrementAvm2Item {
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

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let integer = self.is_integer();
        let value_id = self.get_value();
        let value = value_id.and_then(item_rc);
        let value_type_is_int = value.as_ref().is_some_and(|value| {
            let return_type = value.return_type(value_id.unwrap_or_default());
            must_rc(return_type)
                .as_any()
                .downcast_ref::<TypeItem>()
                .is_some_and(|type_item| type_item.type_eq(&TypeItem::int()))
        });
        let core: As3Expr = match value {
            Some(value) if integer && !value_type_is_int => {
                int_call(value.tokens(local_data).expr_as3())
            }
            Some(value) if value.get_precedence() > PRECEDENCE_ADDITIVE => {
                As3Expr::spanless(As3ExprKind::Paren(vec![
                    value.tokens(local_data).expr_as3(),
                ]))
            }
            Some(value) => value.tokens(local_data).expr_as3(),
            None => As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
        };
        let sum = As3Expr::spanless(As3ExprKind::Binary {
            op: BinOp::Add,
            left: Box::new(core),
            right: Box::new(As3Expr::spanless(As3ExprKind::Number("1".to_string()))),
        });
        if integer {
            ItemTokens::as3_expr(int_call(sum))
        } else {
            ItemTokens::as3_expr(sum)
        }
    }

    fn is_compile_time(&self) -> bool {
        self.get_value().is_some_and(|__value_id| {
            with_item(__value_id, |item| GraphTargetItem::is_compile_time(item)).unwrap_or(false)
        })
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let value = self.get_value().and_then(item_rc)?;
        if self.is_integer() {
            let base = value.get_result()?.to_int32();
            Some(EcmaValue::Number(f64::from(base.wrapping_add(1))))
        } else {
            Some(EcmaValue::Number(value.get_result()?.to_number() + 1.0))
        }
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self, _self_id: ItemId) -> ItemId {
        if self.is_integer() {
            alloc_current(Box::new(TypeItem::int()))
        } else {
            alloc_current(Box::new(TypeItem::number()))
        }
    }

    fn needs_semicolon(&self) -> bool {
        true
    }

    fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<IncrementAvm2Item>()
            .is_some_and(|other_item| {
                self.is_integer() == other_item.is_integer()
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

impl Avm2Item for IncrementAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for IncrementAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// `int(<arg>)` call expression.
fn int_call(arg: As3Expr) -> As3Expr {
    As3Expr::spanless(As3ExprKind::Call {
        callee: Box::new(As3Expr::spanless(As3ExprKind::Ident(Symbol::intern("int")))),
        args: vec![arg],
    })
}

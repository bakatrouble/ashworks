// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.NameValuePair`
//! (the `ConvertAVM2Item` name-unwrap branch is deferred
//! with that item).

use std::any::Any;

use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind, ObjectKey};

use crate::flash::abc::avm2::graph::avm2_graph_target_dialect::Avm2GraphTargetDialect;
use crate::graph::graph_target_item::{
    GraphTargetItem, NOPRECEDENCE, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::ternar_op_item::TernarOpItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code};
use super::double_value_avm2_item::DoubleValueAvm2Item;
use super::integer_value_avm2_item::IntegerValueAvm2Item;
use super::string_avm2_item::StringAvm2Item;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::with_item;
use crate::graph::unit_arena::must_rc;

/// Name-value pair for object literals (Java
/// `NameValuePair`).
#[derive(Debug)]
pub struct NameValuePair {
    avm2: Avm2ItemBase,
    /// Name (Java `name`).
    pub name: ItemId,
}

impl NameValuePair {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            name: arena.copy_subtree(self.name),
        }
    }
}

impl NameValuePair {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            name: self.name,
        }
    }
}

impl NameValuePair {
    /// Constructs the pair (Java constructor: source and
    /// line-start taken from the name item, value stored
    /// in the base `value` field). The typed instruction
    /// views stay `None`: Java recovers them by
    /// `instanceof` cast on the source item, which the
    /// port `Rc<dyn GraphSourceItem>` cannot express;
    /// the source references themselves are preserved.
    #[must_use]
    pub fn new(name: ItemId, value: Option<ItemId>) -> Self {
        let src = with_item(name, |item| item.base().src).unwrap_or_default();
        let line_start = with_item(name, |item| item.base().line_start_item).unwrap_or_default();
        Self {
            avm2: Avm2ItemBase {
                base: TargetBase::new(
                    Some(Avm2GraphTargetDialect::instance()),
                    src,
                    line_start,
                    NOPRECEDENCE,
                    value,
                ),
                instruction: None,
                line_start_ins: None,
            },
            name,
        }
    }

    /// The pair value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// Object-literal key and value (Java `appendTo`
    /// name/value sides): string names stay string keys,
    /// number names stay numeric keys, other names become
    /// parenthesized computed keys (Java NameValuePair
    /// appendTo parenthesization).
    pub(crate) fn key_value(&self, local_data: &LocalData) -> (ObjectKey, As3Expr) {
        let not_coerced =
            with_item(self.name, |item| item.get_not_coerced(self.name)).unwrap_or(self.name);
        let value = self.pair_value(local_data);
        if let Some(s) = must_rc(not_coerced)
            .as_any()
            .downcast_ref::<StringAvm2Item>()
        {
            return (ObjectKey::Str(s.value.clone()), value);
        }
        if is_number_value(not_coerced) {
            let text = with_item(self.name, |item| item.tokens(local_data).render_as3())
                .unwrap_or_default();
            return (ObjectKey::Num(text), value);
        }
        // Java NameValuePair.appendTo (:63-66): a
        // ConvertAVM2Item name typed STRING unwraps to
        // its inner value before printing.
        let unwrapped = must_rc(self.name)
            .as_any()
            .downcast_ref::<super::convert_avm2_item::ConvertAvm2Item>()
            .filter(|convert| {
                must_rc(convert.type_item)
                    .as_any()
                    .downcast_ref::<TypeItem>()
                    .is_some_and(|type_item| type_item.type_eq(&TypeItem::string()))
            })
            .and_then(super::convert_avm2_item::ConvertAvm2Item::get_value)
            .and_then(item_rc);
        let name_expr = match unwrapped {
            Some(inner) => inner.tokens(local_data).expr_as3(),
            None => with_item(self.name, |item| item.tokens(local_data)).map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            ),
        };
        (
            ObjectKey::Computed {
                expr: Box::new(name_expr),
                parenthesized: true,
            },
            value,
        )
    }

    /// Pair value expression (ternary values keep their
    /// legacy parentheses).
    fn pair_value(&self, local_data: &LocalData) -> As3Expr {
        match self.get_value().and_then(item_rc) {
            Some(value) if value.as_any().downcast_ref::<TernarOpItem>().is_some() => {
                As3Expr::spanless(As3ExprKind::Paren(vec![
                    value.tokens(local_data).expr_as3(),
                ]))
            }
            Some(value) => value.tokens(local_data).expr_as3(),
            None => As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
        }
    }

    /// Java `hashCode()` (`73`-based over the name;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        73 * 7 + objects_hash_code(Some(self.name))
    }
}

impl GraphTargetItem for NameValuePair {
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
        visitor.visit(self.name);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let (key, value) = self.key_value(local_data);
        let key_expr = match key {
            ObjectKey::Str(text) => As3Expr::spanless(As3ExprKind::Str(text)),
            ObjectKey::Num(text) => As3Expr::spanless(As3ExprKind::Number(text)),
            ObjectKey::Ident(name) => As3Expr::spanless(As3ExprKind::Ident(name)),
            ObjectKey::Computed {
                expr,
                parenthesized,
            } => {
                if parenthesized {
                    As3Expr::spanless(As3ExprKind::Paren(vec![*expr]))
                } else {
                    *expr
                }
            }
        };
        ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Placeholder(format!(
            "{}:{}",
            ItemTokens::as3_expr(key_expr).render_as3(),
            ItemTokens::as3_expr(value).render_as3()
        ))))
    }

    fn has_side_effect(&self) -> bool {
        with_item(self.name, |item| item.has_side_effect()).unwrap_or_default()
            || self.get_value().is_some_and(|__value_id| {
                with_item(__value_id, |item| GraphTargetItem::has_side_effect(item))
                    .unwrap_or(false)
            })
    }

    fn has_return_value(&self) -> bool {
        true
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
            .downcast_ref::<NameValuePair>()
            .is_some_and(|other_item| {
                objects_value_equals(self.name, other_item.name)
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

impl Avm2Item for NameValuePair {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for NameValuePair {
    fn is_simple_value(&self) -> bool {
        false
    }
}

/// Whether the item is a numeric value item (Java
/// `instanceof NumberValueAVM2Item`): the ported
/// numeric value items are the downcast targets (the
/// marker trait itself is not `Any`-downcastable).
fn is_number_value(item_id: ItemId) -> bool {
    with_item(item_id, |item| {
        let any = item.as_any();
        any.downcast_ref::<IntegerValueAvm2Item>().is_some()
            || any.downcast_ref::<DoubleValueAvm2Item>().is_some()
    })
    .unwrap_or_default()
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConvertAVM2Item`
//! (`toSource` has no Java counterpart here — none
//! ported; the `Object` default result case returns
//! `None` until the ecma ObjectType port).

use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_enum::GraphItem;
use ash_ast::as3::ast::{Expr as As3Expr, ExprKind as As3ExprKind};

use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::integer_value_avm2_item::IntegerValueAvm2Item;
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_arena::item_rc;
use crate::graph::item_arena::must_with_item;
use crate::graph::item_arena::with_item;

/// Whether a return-type item equals the expected
/// `TypeItem` (Java `TypeItem.equals`).
fn return_type_is(item: ItemId, expected: &TypeItem) -> bool {
    with_item(item, |item| {
        item.as_item::<TypeItem>()
            .is_some_and(|type_item| type_item.type_eq(expected))
    })
    .unwrap_or_default()
}

/// Convert item (Java `ConvertAVM2Item`).
#[derive(Debug)]
pub struct ConvertAvm2Item {
    avm2: Avm2ItemBase,
    /// Type to convert to (Java `type`).
    pub type_item: ItemId,
}

impl ConvertAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_item: arena.copy_subtree(self.type_item),
        }
    }
}

impl ConvertAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_item: self.type_item,
        }
    }
}

impl ConvertAvm2Item {
    /// Constructs the item (Java constructor; precedence
    /// and wrapped value from the converted value).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: ItemId,
        type_item: ItemId,
    ) -> Self {
        let precedence = with_item(value, GraphItem::get_precedence).unwrap_or_default();
        Self {
            avm2: Avm2ItemBase::new_with_value(
                instruction,
                line_start_ins,
                precedence,
                Some(value),
            ),
            type_item,
        }
    }

    /// The converted value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` (`23`-based over the type;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        23 * 3 + objects_hash_code(Some(self.type_item))
    }
}

impl ConvertAvm2Item {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.avm2.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.avm2.base
    }

    pub(crate) fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.type_item);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        // Same for CoerceAVM2Item (upstream note).
        let mut display_convert = true;
        let Some(value_id) = self.get_value() else {
            return ItemTokens::as3_expr(ItemTokens::as3_parsed(""));
        };
        let Some(value) = item_rc(value_id) else {
            return ItemTokens::as3_expr(ItemTokens::as3_parsed(""));
        };
        let value_return_type = value.return_type(value_id);
        let type_name = render_item_empty(self.type_item);
        match type_name.as_str() {
            "Boolean" => {
                display_convert = !return_type_is(value_return_type, &TypeItem::boolean());
            }
            "Number" => {
                display_convert = !return_type_is(value_return_type, &TypeItem::int())
                    && !return_type_is(value_return_type, &TypeItem::number())
                    && !return_type_is(value_return_type, &TypeItem::from_name(Some("uint")));
            }
            "float" => {
                display_convert = !return_type_is(value_return_type, &TypeItem::int())
                    && !return_type_is(value_return_type, &TypeItem::from_name(Some("float")))
                    && !return_type_is(value_return_type, &TypeItem::from_name(Some("uint")));
            }
            "int" => {
                display_convert = !return_type_is(value_return_type, &TypeItem::int());
            }
            "uint" => {
                if return_type_is(value_return_type, &TypeItem::int())
                    && let Some(int_value) = value.as_item::<IntegerValueAvm2Item>()
                {
                    display_convert = int_value.value < 0;
                } else {
                    display_convert =
                        !return_type_is(value_return_type, &TypeItem::from_name(Some("uint")));
                }
            }
            "String" => {
                display_convert = !return_type_is(value_return_type, &TypeItem::string())
                    && !return_type_is(value_return_type, &TypeItem::from_name(Some("null")));
            }
            _ => {}
        }
        if display_convert {
            let callee = with_item(self.type_item, |item| item.tokens(shared, state)).map_or_else(
                || As3Expr::spanless(As3ExprKind::Placeholder(String::new())),
                ItemTokens::expr_as3,
            );
            ItemTokens::as3_expr(As3Expr::spanless(As3ExprKind::Call {
                callee: Box::new(callee),
                args: vec![value.tokens(shared, state).expr_as3()],
            }))
        } else {
            value.tokens(shared, state)
        }
    }

    pub(crate) fn get_not_coerced(&self, self_id: ItemId) -> ItemId {
        match self.get_value() {
            Some(value) => must_with_item(value, |item| item.get_not_coerced(value)),
            None => self_id,
        }
    }

    pub(crate) fn get_not_coerced_no_dup(&self, self_id: ItemId) -> ItemId {
        match self.get_value() {
            Some(value) => must_with_item(value, |item| item.get_not_coerced_no_dup(value)),
            None => self_id,
        }
    }

    pub(crate) fn is_compile_time(&self) -> bool {
        self.get_value().is_some_and(|__value_id| {
            with_item(__value_id, GraphItem::is_converted_compile_time).unwrap_or(false)
        })
    }

    pub(crate) fn get_result(&self) -> Option<EcmaValue> {
        let value = self.get_value().and_then(item_rc)?;
        let type_name = render_item_empty(self.type_item);
        match type_name.as_str() {
            "Boolean" => value
                .get_result()
                .map(|result| EcmaValue::Bool(result.to_boolean())),
            "Number" => value
                .get_result()
                .map(|result| EcmaValue::Number(result.to_number())),
            "int" => value
                .get_result()
                .map(|result| EcmaValue::Number(f64::from(result.to_int32()))),
            "uint" => value
                .get_result()
                .map(|result| EcmaValue::Number(f64::from(result.to_int32().cast_unsigned()))),
            // Java ConvertAVM2Item case "String":
            // value.getResultAsString() (never null).
            "String" => Some(EcmaValue::Str(value.get_result_as_string())),
            "Object" => value.get_result(),
            _ => None,
        }
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(&self, _self_id: ItemId) -> ItemId {
        self.type_item
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        other
            .as_item::<ConvertAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.type_item, other_item.type_item)
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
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

impl Avm2Item for ConvertAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for ConvertAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

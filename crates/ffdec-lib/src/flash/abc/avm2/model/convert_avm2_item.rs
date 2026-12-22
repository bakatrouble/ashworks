// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.ConvertAVM2Item`
//! (`toSource` has no Java counterpart here — none
//! ported; the `Object` default result case returns
//! `None` until the ecma ObjectType port).

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::integer_value_avm2_item::IntegerValueAvm2Item;

/// Whether a return-type item equals the expected
/// `TypeItem` (Java `TypeItem.equals`).
fn return_type_is(item: &dyn GraphTargetItem, expected: &TypeItem) -> bool {
    item.as_any()
        .downcast_ref::<TypeItem>()
        .is_some_and(|type_item| type_item.type_eq(expected))
}

/// Convert item (Java `ConvertAVM2Item`).
#[derive(Debug)]
pub struct ConvertAvm2Item {
    avm2: Avm2ItemBase,
    /// Type to convert to (Java `type`).
    pub type_item: crate::graph::item_arena::ItemId,
}

impl ConvertAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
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
        value: crate::graph::item_arena::ItemId,
        type_item: crate::graph::item_arena::ItemId,
    ) -> Self {
        let precedence = crate::graph::item_arena::with_item(value, |item| item.get_precedence())
            .unwrap_or_default();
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
    pub fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` (`23`-based over the type;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        23 * 3 + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.type_item)))
    }
}

impl GraphTargetItem for ConvertAvm2Item {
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
        visitor.visit(self.type_item);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    #[expect(
        clippy::expect_used,
        reason = "value_id checked Some by the item_rc guard above"
    )]
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Same for CoerceAVM2Item (upstream note).
        let mut display_convert = true;
        let value_id = self.get_value();
        let Some(value) = value_id.and_then(crate::graph::item_arena::item_rc) else {
            return ItemTokens::literal_as3("");
        };
        let value_return_type = value.return_type(value_id.expect("checked above"));
        let type_name = render_item_empty(&**crate::graph::unit_arena::must_rc(self.type_item));
        match type_name.as_str() {
            "Boolean" => {
                display_convert = !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::boolean(),
                );
            }
            "Number" => {
                display_convert = !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::int(),
                ) && !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::number(),
                ) && !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::from_name(Some("uint")),
                );
            }
            "float" => {
                display_convert = !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::int(),
                ) && !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::from_name(Some("float")),
                ) && !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::from_name(Some("uint")),
                );
            }
            "int" => {
                display_convert = !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::int(),
                );
            }
            "uint" => {
                if return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::int(),
                ) && let Some(int_value) = value.as_any().downcast_ref::<IntegerValueAvm2Item>()
                {
                    display_convert = int_value.value < 0;
                } else {
                    display_convert = !return_type_is(
                        &**crate::graph::unit_arena::must_rc(value_return_type),
                        &TypeItem::from_name(Some("uint")),
                    );
                }
            }
            "String" => {
                display_convert = !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::string(),
                ) && !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::from_name(Some("null")),
                );
            }
            _ => {}
        }
        let value_toks = value.tokens(local_data).render_as3();
        let body: String = if display_convert {
            format!(
                "{}({value_toks})",
                crate::graph::item_arena::with_item(self.type_item, |item| item.tokens(local_data))
                    .unwrap_or_default()
                    .render_as3()
            )
        } else {
            value_toks
        };
        ItemTokens::literal_as3(&(body))
    }

    #[expect(clippy::expect_used, reason = "unit arena installed by callers")]
    fn get_not_coerced(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match self.get_value() {
            Some(value) => {
                crate::graph::item_arena::with_item(value, |item| item.get_not_coerced(value))
                    .expect("unit arena installed")
            }
            None => self_id,
        }
    }

    #[expect(clippy::expect_used, reason = "unit arena installed by callers")]
    fn get_not_coerced_no_dup(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        match self.get_value() {
            Some(value) => crate::graph::item_arena::with_item(value, |item| {
                item.get_not_coerced_no_dup(value)
            })
            .expect("unit arena installed"),
            None => self_id,
        }
    }

    fn is_compile_time(&self) -> bool {
        self.get_value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                crate::graph::graph_target_item::GraphTargetItem::is_converted_compile_time(item)
            })
            .unwrap_or(false)
        })
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let value = self
            .get_value()
            .and_then(crate::graph::item_arena::item_rc)?;
        let type_name = render_item_empty(&**crate::graph::unit_arena::must_rc(self.type_item));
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

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.type_item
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
            .downcast_ref::<ConvertAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.type_item, other_item.type_item)
                    && match (self.get_value(), other_item.get_value()) {
                        (None, None) => true,
                        (Some(a), Some(b)) => objects_value_equals(a, b),
                        _ => false,
                    }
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

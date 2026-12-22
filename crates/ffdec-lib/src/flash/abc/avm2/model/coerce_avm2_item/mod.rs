// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.abc.avm2.model.CoerceAVM2Item`
//! (`toSource` deferred with `AVM2SourceGenerator`;
//! `isDowncast`/`isAssignableTo` ported over
//! `LocalData.abc_index`, CoerceAVM2Item.java:154-209).

pub mod downcast;

use std::any::Any;
use std::rc::Rc;

use crate::flash::EcmaValue;
use crate::flash::abc::avm2::instructions::Avm2Instruction;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase, objects_value_equals};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::apply_type_avm2_item::ApplyTypeAvm2Item;
use super::avm2_item::{Avm2Item, Avm2ItemBase, objects_hash_code, render_item_empty};
use super::integer_value_avm2_item::IntegerValueAvm2Item;

/// Whether a return-type item equals the expected
/// `TypeItem` (Java `TypeItem.equals`).
fn return_type_is(item: &dyn GraphTargetItem, expected: &TypeItem) -> bool {
    item.as_any()
        .downcast_ref::<TypeItem>()
        .is_some_and(|type_item| type_item.type_eq(expected))
}

/// Coerce item (Java `CoerceAVM2Item`).
#[derive(Debug)]
pub struct CoerceAvm2Item {
    avm2: Avm2ItemBase,
    /// Type (Java `typeObj`).
    pub type_obj: crate::graph::item_arena::ItemId,
}

impl CoerceAvm2Item {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_obj: arena.copy_subtree(self.type_obj),
        }
    }
}

impl CoerceAvm2Item {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            avm2: self.avm2.clone(),
            type_obj: self.type_obj,
        }
    }
}

impl CoerceAvm2Item {
    /// Constructs the item (Java constructor; precedence
    /// and wrapped value from the coerced value).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<Avm2Instruction>>,
        line_start_ins: Option<Rc<Avm2Instruction>>,
        value: crate::graph::item_arena::ItemId,
        type_obj: crate::graph::item_arena::ItemId,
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
            type_obj,
        }
    }

    /// The coerced value (Java base `value` field).
    #[must_use]
    pub fn get_value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.avm2.base.value
    }

    /// Java `hashCode()` (`67`-based over the type;
    /// child hash via `objects_hash_code`, see
    /// `avm2_item`).
    #[must_use]
    pub fn java_hash_code(&self) -> i32 {
        67 * 5 + objects_hash_code(Some(&**crate::graph::unit_arena::must_rc(self.type_obj)))
    }
}

impl GraphTargetItem for CoerceAvm2Item {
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
        visitor.visit(self.type_obj);
        if let Some(value) = self.get_value() {
            visitor.visit(value);
        }
    }

    #[expect(
        clippy::expect_used,
        reason = "value_id checked Some by the item_rc guard above"
    )]
    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        // Same for ConvertAVM2Item (upstream note).
        let display_coerce;
        let value_id = self.get_value();
        let Some(value) = value_id.and_then(crate::graph::item_arena::item_rc) else {
            return ItemTokens::literal_as3("");
        };
        let value_return_type = value.return_type(value_id.expect("checked above"));
        let type_name = render_item_empty(&**crate::graph::unit_arena::must_rc(self.type_obj));
        match type_name.as_str() {
            "Boolean" => {
                display_coerce = !return_type_is(
                    &**crate::graph::unit_arena::must_rc(value_return_type),
                    &TypeItem::boolean(),
                );
            }
            "Number" => {
                display_coerce = !return_type_is(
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
                display_coerce = !return_type_is(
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
                display_coerce = !return_type_is(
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
                    display_coerce = int_value.value < 0;
                } else {
                    display_coerce = !return_type_is(
                        &**crate::graph::unit_arena::must_rc(value_return_type),
                        &TypeItem::from_name(Some("uint")),
                    );
                }
            }
            // "*" and "String" never display; the default
            // arm displays only downcasts (Java `isDowncast`).
            _ => {
                display_coerce = value_id.is_some_and(|value_id| {
                    downcast::is_downcast(
                        local_data.abc_index.as_deref(),
                        value_id,
                        &**crate::graph::unit_arena::must_rc(value_return_type),
                        &**crate::graph::unit_arena::must_rc(self.type_obj),
                        local_data.abc.as_ref(),
                    )
                });
            }
        }
        let value_toks = value.tokens(local_data).render_as3();
        let body: String = if display_coerce {
            format!(
                "{}({value_toks})",
                crate::graph::item_arena::with_item(self.type_obj, |item| item.tokens(local_data))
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
        let type_name = render_item_empty(&**crate::graph::unit_arena::must_rc(self.type_obj));
        match type_name.as_str() {
            "String" | "Boolean" | "int" | "uint" | "Number" | "float" | "float4" => {
                self.get_value().is_some_and(|__value_id| {
                    crate::graph::item_arena::with_item(__value_id, |item| {
                        crate::graph::graph_target_item::GraphTargetItem::is_converted_compile_time(
                            item,
                        )
                    })
                    .unwrap_or(false)
                })
            }
            _ => false,
        }
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let value = self
            .get_value()
            .and_then(crate::graph::item_arena::item_rc)?;
        let result = value.get_result()?;
        let type_name = render_item_empty(&**crate::graph::unit_arena::must_rc(self.type_obj));
        match type_name.as_str() {
            "String" => match result {
                EcmaValue::Null | EcmaValue::Undefined => Some(EcmaValue::Null),
                _ => Some(EcmaValue::Str(result.to_string_value())),
            },
            _ => Some(result),
        }
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        let type_rc = crate::graph::unit_arena::must_rc(self.type_obj);
        let any = type_rc.as_any();
        if any.downcast_ref::<UnboundedTypeItem>().is_some()
            || any.downcast_ref::<ApplyTypeAvm2Item>().is_some()
            || any.downcast_ref::<TypeItem>().is_some()
        {
            return self.type_obj;
        }
        crate::graph::item_arena::alloc_current(Box::new(TypeItem::from_name(Some(
            &render_item_empty(&**crate::graph::unit_arena::must_rc(self.type_obj)),
        ))))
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
            .downcast_ref::<CoerceAvm2Item>()
            .is_some_and(|other_item| {
                objects_value_equals(self.type_obj, other_item.type_obj)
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

impl Avm2Item for CoerceAvm2Item {
    fn avm2_base(&self) -> &Avm2ItemBase {
        &self.avm2
    }

    fn avm2_base_mut(&mut self) -> &mut Avm2ItemBase {
        &mut self.avm2
    }
}

impl SimpleValue for CoerceAvm2Item {
    fn is_simple_value(&self) -> bool {
        false
    }
}

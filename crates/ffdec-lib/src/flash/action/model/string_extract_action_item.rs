// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of `StringExtractActionItem.java` and
//! `MBStringExtractActionItem.java` (macro pair sharing
//! the static substring computation; `toSource`
//! deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110); substring
//! indexing operates on UTF-16 units as Java
//! `String.substring` does; `getResult` requires all
//! three operand results (missing-result stance).

use std::any::Any;

use crate::flash::EcmaValue;
use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

/// Java static substring computation (`EcmaScript`
/// conversions, 1-based index clamped as upstream).
#[must_use]
pub fn substring_result(value: &EcmaValue, index: &EcmaValue, count: &EcmaValue) -> EcmaValue {
    let text = value.to_string_value();
    let units: Vec<u16> = text.encode_utf16().collect();
    let length = i32::try_from(units.len()).unwrap_or(i32::MAX);
    let mut idx = index.to_int32() - 1;
    if idx < 0 {
        idx = 0;
    } else if idx > length {
        return EcmaValue::Str(String::new());
    }
    let mut cnt = count.to_int32();
    if cnt < 0 {
        cnt = length;
    }
    let end = usize::try_from(idx + cnt)
        .unwrap_or(usize::MAX)
        .min(units.len());
    let start = usize::try_from(idx).unwrap_or(0);
    EcmaValue::Str(String::from_utf16_lossy(&units[start..end]))
}

macro_rules! string_extract_item {
    ($name:ident, $printed:expr, $space_arg:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            action_item: ActionItemBase,
            /// Start index, 1-based (Java `index`).
            pub index: crate::graph::item_arena::ItemId,
            /// Character count (Java `count`).
            pub count: crate::graph::item_arena::ItemId,
        }

        impl $name {
            /// Field-wise copy (explicit arena copy primitive).
            #[must_use]
            pub fn arena_copy(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    index: self.index,
                    count: self.count,
                }
            }

            /// Field-wise mapped copy (sub-item ids remapped
            /// via `ItemArena::copy_subtree`).
            #[must_use]
            pub fn arena_copy_mapped(
                &self,
                arena: &mut crate::graph::item_arena::ItemArena,
            ) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    index: arena.copy_subtree(self.index),
                    count: arena.copy_subtree(self.count),
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor;
            /// the string operand goes into the base
            /// value as in Java's `super(..., value)`).
            #[must_use]
            pub fn new(
                instruction: Option<crate::graph::item_arena::SourceId>,
                line_start_ins: Option<crate::graph::item_arena::SourceId>,
                value: crate::graph::item_arena::ItemId,
                index: crate::graph::item_arena::ItemId,
                count: crate::graph::item_arena::ItemId,
            ) -> Self {
                Self {
                    action_item: ActionItemBase::with_value(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_PRIMARY,
                        Some(value),
                    ),
                    index,
                    count,
                }
            }

            /// The string operand (Java `value` field;
            /// always set by the constructor).
            #[must_use]
            pub fn value(&self) -> crate::graph::item_arena::ItemRc {
                crate::graph::unit_arena::must_rc(
                    self.action_item
                        .base
                        .value
                        .expect("value set by constructor"),
                )
            }
        }

        impl Clone for $name {
            fn clone(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    index: self.index,
                    count: self.count,
                }
            }
        }

        impl GraphTargetItem for $name {
            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn get_through_not_compilable(
                &self,
                self_id: crate::graph::item_arena::ItemId,
            ) -> Option<crate::graph::item_arena::ItemId> {
                Some(self_id)
            }

            fn base(&self) -> &TargetBase {
                &self.action_item.base
            }

            fn base_mut(&mut self) -> &mut TargetBase {
                &mut self.action_item.base
            }

            fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                if let Some(value_id) = self.base().value {
                    visitor.visit(value_id);
                }
                visitor.visit(self.index);
                visitor.visit(self.count);
            }

            fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
                // Java: super (base + value) plus index
                // and count sources.
                let mut ret: Vec<GraphSourceItemPos> = Vec::new();
                if let Some(src) = &self.base().src {
                    ret.push(GraphSourceItemPos::new(src.clone(), self.get_pos()));
                }
                ret.extend(
                    self.base()
                        .more_src
                        .iter()
                        .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
                );
                ret.extend(self.value().get_needed_sources());
                ret.extend(
                    crate::graph::item_arena::with_item(self.index, |item| {
                        item.get_needed_sources()
                    })
                    .unwrap_or_default(),
                );
                ret.extend(
                    crate::graph::item_arena::with_item(self.count, |item| {
                        item.get_needed_sources()
                    })
                    .unwrap_or_default(),
                );
                ret
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let args = [
                    self.value().tokens(local_data).render_as2(),
                    crate::graph::item_arena::with_item(self.index, |item| item.tokens(local_data))
                        .unwrap_or_default()
                        .render_as2(),
                    crate::graph::item_arena::with_item(self.count, |item| item.tokens(local_data))
                        .unwrap_or_default()
                        .render_as2(),
                ];
                ItemTokens::literal_as2(
                    &(crate::flash::action::model::action_item::call_tokens($printed, &args)),
                )
            }

            fn get_result(&self) -> Option<EcmaValue> {
                let value = self.value().get_result()?;
                let index =
                    crate::graph::item_arena::with_item(self.index, |item| item.get_result())
                        .unwrap_or_default()?;
                let count =
                    crate::graph::item_arena::with_item(self.count, |item| item.get_result())
                        .unwrap_or_default()?;
                Some(substring_result(&value, &index, &count))
            }

            fn has_return_value(&self) -> bool {
                true
            }

            fn return_type(
                &self,
                _self_id: crate::graph::item_arena::ItemId,
            ) -> crate::graph::item_arena::ItemId {
                crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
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

            fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => {
                        self.value().item_equals(&other_item.value())
                            && crate::graph::item_arena::with_item(self.index, |item| {
                                item.item_equals(&crate::graph::unit_arena::must_rc(
                                    other_item.index,
                                ))
                            })
                            .unwrap_or_default()
                            && crate::graph::item_arena::with_item(self.count, |item| {
                                item.item_equals(&crate::graph::unit_arena::must_rc(
                                    other_item.count,
                                ))
                            })
                            .unwrap_or_default()
                    }
                    None => false,
                }
            }

            fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => {
                        crate::graph::graph_target_item::helpers::objects_value_equals_rc(
                            &self.value(),
                            &other_item.value(),
                        ) && objects_value_equals(self.index, other_item.index)
                            && objects_value_equals(self.count, other_item.count)
                    }
                    None => false,
                }
            }
        }

        impl ActionItem for $name {
            fn action_item_base(&self) -> &ActionItemBase {
                &self.action_item
            }

            fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
                &mut self.action_item
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
}

string_extract_item!(
    StringExtractActionItem,
    "substring",
    2,
    "String extract (Java `StringExtractActionItem`)."
);
string_extract_item!(
    MBStringExtractActionItem,
    "mbsubstring",
    3,
    "MB string extract (Java `MBStringExtractActionItem`)."
);

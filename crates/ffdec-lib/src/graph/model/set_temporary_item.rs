// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.SetTemporaryItem`: set temporary item.

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_target_dialect::GraphTargetDialect;
use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::has_temp_index::HasTempIndex;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;

/// Whether the suffix is shown when printing (Java
/// `SHOW_SUFFIX = false`).
const SHOW_SUFFIX: bool = false;

/// SetTemporaryItem (Java `SetTemporaryItem`).
#[derive(Debug)]
pub struct SetTemporaryItem {
    base: TargetBase,
    /// Temporary index (Java `tempIndex`).
    pub temp_index: i32,
    /// Declaration (Java `declaration`).
    pub declaration: bool,
    /// Reference count (Java `refCount`).
    pub ref_count: i32,
    suffix: String,
}

impl SetTemporaryItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            temp_index: self.temp_index,
            declaration: self.declaration,
            ref_count: self.ref_count,
            suffix: self.suffix.clone(),
        }
    }
}

impl SetTemporaryItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            temp_index: self.temp_index,
            declaration: self.declaration,
            ref_count: self.ref_count,
            suffix: self.suffix.clone(),
        }
    }
}

impl SetTemporaryItem {
    /// Constructs the item (Java constructor; value stored in the
    /// base `value` field as in Java `super(..., value)`).
    pub fn new(
        dialect: Option<Rc<dyn GraphTargetDialect>>,
        src: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        value: crate::graph::item_arena::ItemId,
        temp_index: i32,
        suffix: impl Into<String>,
        ref_count: i32,
    ) -> Self {
        Self {
            base: TargetBase::new(
                dialect,
                src,
                line_start_ins,
                crate::graph::graph_target_item::PRECEDENCE_ASSIGNMENT,
                Some(value),
            ),
            temp_index,
            declaration: false,
            ref_count,
            suffix: suffix.into(),
        }
    }

    /// The wrapped value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.base.value
    }

    /// Suffix (Java `getSuffix()`).
    #[must_use]
    pub fn suffix(&self) -> &str {
        &self.suffix
    }
}

impl HasTempIndex for SetTemporaryItem {
    fn get_temp_index(&self) -> i32 {
        self.temp_index
    }
}

impl SimpleValue for SetTemporaryItem {
    fn is_simple_value(&self) -> bool {
        // Java: value is SimpleValue && value.isSimpleValue()
        self.value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                super::super::simple_value::SimpleValue::is_simple_value(item)
            })
            .unwrap_or(false)
        })
    }
}

impl SetTemporaryItem {
    fn tokens_text(&self, local_data: &LocalData) -> String {
        if let Some(value) = self.value() {
            let val =
                crate::graph::model::has_temp_index::unwrap_temp_chain(value, self.temp_index);
            if self.declaration {
                if let Some(dialect) = &self.base.dialect {
                    let suffix = if SHOW_SUFFIX { self.suffix() } else { "" };
                    return dialect
                        .temporary_declaration_tokens(local_data, suffix, self.temp_index, val)
                        .into_as3();
                }
                return String::new();
            }
        }
        let suffix_toks: String = (if SHOW_SUFFIX {
            // Single interpolation is the StaticLiteral ->
            // Tokens<L> conversion (no generic literal ctor).
            Some(self.suffix().to_string())
        } else {
            None
        })
        .unwrap_or_default();
        let value_toks: String = self.value().map_or_default(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |value| {
                value
                    .tokens_try_with(__value_id, local_data, "", false)
                    .into_as3()
            })
            .unwrap_or_default()
        });
        format!("_temp{suffix_toks}_{} = {value_toks}", self.temp_index)
    }
}

impl GraphTargetItem for SetTemporaryItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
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
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::ItemTokens::shared(
            self.tokens_text(local_data),
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
        )
    }

    fn is_compile_time(&self) -> bool {
        self.value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                super::super::graph_target_item::GraphTargetItem::is_compile_time(item)
            })
            .unwrap_or(false)
        })
    }

    fn is_variable_computed(&self) -> bool {
        self.value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                super::super::graph_target_item::GraphTargetItem::is_variable_computed(item)
            })
            .unwrap_or(false)
        })
    }

    fn has_side_effect(&self) -> bool {
        self.value().is_some_and(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                super::super::graph_target_item::GraphTargetItem::has_side_effect(item)
            })
            .unwrap_or(false)
        })
    }

    fn get_result(&self) -> Option<crate::flash::EcmaValue> {
        self.value().and_then(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |item| {
                super::super::graph_target_item::GraphTargetItem::get_result(item)
            })
            .unwrap_or_default()
        })
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(self.value().map_or_else(
            crate::graph::type_item::TypeItem::unbounded_boxed,
            |__value_id| {
                crate::graph::item_arena::clone_id(
                    crate::graph::item_arena::with_item(__value_id, |value| {
                        value.return_type(__value_id)
                    })
                    .unwrap_or_else(|| {
                        crate::graph::item_arena::alloc_current(
                            crate::graph::type_item::TypeItem::unbounded_boxed(),
                        )
                    }),
                )
            },
        ))
    }

    fn get_not_coerced(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                crate::graph::item_arena::with_item(__value_id, |value| {
                    value.get_not_coerced(__value_id)
                })
                .unwrap_or(self_id)
            },
        )
    }

    fn get_not_coerced_no_dup(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self_id
    }

    fn get_through_register(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                crate::graph::item_arena::with_item(__value_id, |value| {
                    value.get_through_register(__value_id)
                })
                .unwrap_or(self_id)
            },
        )
    }

    fn get_through_duplicate(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                crate::graph::item_arena::with_item(__value_id, |value| {
                    value.get_through_duplicate(__value_id)
                })
                .unwrap_or(self_id)
            },
        )
    }

    fn simplify(
        &self,
        _implicit_coerce: &str,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        // Java simplify() returns this.
        self_id
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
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

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.model.PushItem`: push item
//! on the stack. The pushed value lives in `TargetBase.value`
//! (Java `super(..., value)`), with dialect/src/precedence copied
//! from it (Java constructor).

use std::any::Any;

use crate::graph::graph_target_item::{GraphTargetItem, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Push item (Java `PushItem`).
#[derive(Debug)]
pub struct PushItem {
    base: TargetBase,
    /// As comment (Java `asComment`).
    pub as_comment: bool,
    /// Comment text (Java `comment`).
    pub comment: Option<String>,
}

impl PushItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            as_comment: self.as_comment,
            comment: self.comment.clone(),
        }
    }
}

impl PushItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            as_comment: self.as_comment,
            comment: self.comment.clone(),
        }
    }
}

impl PushItem {
    /// Constructs a push item over `value` (Java constructor).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "the pushed value resolves in the unit arena"
    )]
    pub fn new(value: crate::graph::item_arena::ItemId) -> Self {
        let mut base = crate::graph::item_arena::item_rc(value)
            .expect("unit arena")
            .base()
            .clone_without_value();
        base.value = Some(value);
        Self {
            base,
            as_comment: false,
            comment: None,
        }
    }

    /// The pushed value (Java `value` field).
    #[must_use]
    pub fn value(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.base.value
    }
}

impl SimpleValue for PushItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl PushItem {
    fn tokens_text(&self, local_data: &LocalData) -> String {
        // Java: value.appendTry(localData) in both branches.
        let value_toks: String = self.value().map_or_default(|__value_id| {
            crate::graph::item_arena::with_item(__value_id, |value| {
                value
                    .tokens_try_with(__value_id, local_data, "", false)
                    .into_as3()
            })
            .unwrap_or_default()
        });
        if self.as_comment {
            value_toks
        } else {
            format!("§§push({value_toks})")
        }
    }
}

impl GraphTargetItem for PushItem {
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

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn get_not_coerced(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                crate::graph::item_arena::with_item(__value_id, |v| v.get_not_coerced(__value_id))
                    .unwrap_or(self_id)
            },
        )
    }

    fn get_not_coerced_no_dup(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                crate::graph::item_arena::with_item(__value_id, |v| {
                    v.get_not_coerced_no_dup(__value_id)
                })
                .unwrap_or(self_id)
            },
        )
    }

    fn get_through_register(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self.value().map_or_else(
            || self_id,
            |__value_id| {
                crate::graph::item_arena::with_item(__value_id, |v| {
                    v.get_through_register(__value_id)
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
                crate::graph::item_arena::with_item(__value_id, |v| {
                    v.get_through_duplicate(__value_id)
                })
                .unwrap_or(self_id)
            },
        )
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        // Java equals: value equality under Objects.equals.
        match other.as_any().downcast_ref::<PushItem>() {
            Some(other_push) => match (
                self.value().and_then(crate::graph::item_arena::item_rc),
                other_push.value(),
            ) {
                (Some(a), Some(b)) => a.item_equals(&crate::graph::unit_arena::must_rc(b)),
                (None, None) => true,
                _ => false,
            },
            None => false,
        }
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

/// Java `hashCode()` = 3.
#[must_use]
pub fn java_hash_code() -> i32 {
    3
}

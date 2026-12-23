// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.NotCompileTimeItem`: wraps
//! an item that cannot be statically computed.

use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::SourceId;
use crate::graph::item_arena::with_item;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Item that cannot be statically computed (Java
/// `NotCompileTimeItem`).
pub struct NotCompileTimeItem {
    base: TargetBase,
    /// The wrapped object (Java `object`, public in Java).
    pub object: Option<ItemId>,
}

impl NotCompileTimeItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            object: self.object.map(|id| arena.copy_subtree(id)),
        }
    }
}

impl NotCompileTimeItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            object: self.object,
        }
    }
}

impl std::fmt::Debug for NotCompileTimeItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotCompileTimeItem")
            .field("has_object", &self.object.is_some())
            .finish_non_exhaustive()
    }
}

impl NotCompileTimeItem {
    /// Constructs a not-compile-time item (Java constructor:
    /// instruction, line-start instruction, wrapped object).
    #[must_use]
    pub fn new(
        instruction: Option<SourceId>,
        line_start_ins: Option<SourceId>,
        object: Option<ItemId>,
    ) -> Self {
        Self {
            base: TargetBase::new(None, instruction, line_start_ins, NOPRECEDENCE, None),
            object,
        }
    }

    /// Through the wrapped object (Java `getThroughNotCompilable`):
    /// returns the wrapped item itself (the Java recursion through
    /// nested wrappers collapses to the innermost via the trait
    /// method the wrapper implements below).
    #[must_use]
    pub fn through(&self) -> Option<ItemId> {
        self.object
    }
}

impl SimpleValue for NotCompileTimeItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl NotCompileTimeItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        // Java: object.toString(localData) (NPEs on null).
        self.object.map_or_else(
            || ItemTokens::empty(shared_is_as3(self.base().dialect.as_deref(), shared, state)),
            |object| {
                with_item(object, |item| item.tokens(shared, state))
                    .unwrap_or_else(|| ItemTokens::empty(shared.is_as3()))
            },
        )
    }

    pub(crate) fn has_return_value(&self) -> bool {
        // Java: object.hasReturnValue() (NPEs on null object).
        self.object.is_some_and(|oid| {
            with_item(oid, super::item_enum::GraphItem::has_return_value).unwrap_or_default()
        })
    }

    pub(crate) fn return_type(_self_id: ItemId) -> ItemId {
        TypeItem::unbounded_boxed()
    }

    pub(crate) fn get_through_not_compilable(&self, _self_id: ItemId) -> Option<ItemId> {
        // Java: null object -> null; else object's through-item.
        self.object.and_then(|oid| {
            with_item(oid, |object| object.get_through_not_compilable(oid)).flatten()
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

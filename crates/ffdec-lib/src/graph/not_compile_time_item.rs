// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.NotCompileTimeItem`: wraps
//! an item that cannot be statically computed.

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Item that cannot be statically computed (Java
/// `NotCompileTimeItem`).
pub struct NotCompileTimeItem {
    base: TargetBase,
    /// The wrapped object (Java `object`, public in Java).
    pub object: Option<crate::graph::item_arena::ItemId>,
}

impl NotCompileTimeItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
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
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        object: Option<crate::graph::item_arena::ItemId>,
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
    pub fn through(&self) -> Option<crate::graph::item_arena::ItemId> {
        self.object
    }
}

impl SimpleValue for NotCompileTimeItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl NotCompileTimeItem {
    fn tokens_text(&self, local_data: &LocalData) -> String {
        // Java: object.toString(localData) (NPEs on null).
        let inner: String = self.object.map_or_default(|object| {
            crate::graph::item_arena::with_item(object, |item| item.tokens(local_data))
                .map_or_default(super::item_tokens::ItemTokens::into_as3)
        });
        inner
    }
}

impl GraphTargetItem for NotCompileTimeItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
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
        false
    }

    fn has_return_value(&self) -> bool {
        // Java: object.hasReturnValue() (NPEs on null object).
        self.object.is_some_and(|oid| {
            crate::graph::item_arena::with_item(oid, |o| o.has_return_value()).unwrap_or_default()
        })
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

    fn get_through_not_compilable<'a>(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        // Java: null object -> null; else object's through-item.
        self.object.and_then(|oid| {
            crate::graph::item_arena::with_item(oid, |object| {
                object.get_through_not_compilable(oid)
            })
            .flatten()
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

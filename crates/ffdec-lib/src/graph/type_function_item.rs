// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.TypeFunctionItem`:
//! a function type (`Function[String]` style).
//!
//! Java statics (`BOOLEAN`/`STRING`/`ARRAY`) become associated
//! functions; `UNBOUNDED` aliases `TypeItem.UNBOUNDED`.

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

/// Function type item (Java `TypeFunctionItem`).
#[derive(Debug)]
pub struct TypeFunctionItem {
    base: TargetBase,
    /// Full type name (Java `fullTypeName`).
    pub full_type_name: String,
}

impl TypeFunctionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            full_type_name: self.full_type_name.clone(),
        }
    }
}

impl TypeFunctionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            full_type_name: self.full_type_name.clone(),
        }
    }
}

impl TypeFunctionItem {
    /// Constructs a function type (Java constructor).
    pub fn new(full_type_name: impl Into<String>) -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
            full_type_name: full_type_name.into(),
        }
    }

    /// `BOOLEAN` function type.
    #[must_use]
    pub fn boolean() -> Self {
        Self::new("Boolean")
    }

    /// `STRING` function type.
    #[must_use]
    pub fn string() -> Self {
        Self::new("String")
    }

    /// `ARRAY` function type.
    #[must_use]
    pub fn array() -> Self {
        Self::new("Array")
    }

    /// Java `hashCode()` shape (`83`-based over the name).
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        83 * 7 + crate::graph::dotted_chain::java_string_hash(&self.full_type_name)
    }

    /// Java `equals`: by full type name (same class in Java).
    #[must_use]
    pub fn type_eq(&self, other: &TypeFunctionItem) -> bool {
        self.full_type_name == other.full_type_name
    }
}

impl SimpleValue for TypeFunctionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl TypeFunctionItem {}

impl GraphTargetItem for TypeFunctionItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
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

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        self_id
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<TypeFunctionItem>() {
            Some(other_type) => self.type_eq(other_type),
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

impl std::fmt::Display for TypeFunctionItem {
    /// Java `toString()` = `Function[<name>]`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Function[{}]", self.full_type_name)
    }
}

/// Java `TypeFunctionItem.UNBOUNDED` alias of `TypeItem.UNBOUNDED`.
#[must_use]
pub fn unbounded_boxed() -> Box<dyn GraphTargetItem> {
    TypeItem::unbounded_boxed()
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.TypeFunctionItem`:
//! a function type (`Function[String]` style).
//!
//! Java statics (`BOOLEAN`/`STRING`/`ARRAY`) become associated
//! functions; `UNBOUNDED` aliases `TypeItem.UNBOUNDED`.

use crate::graph::graph_target_item::{GraphTargetItem, NOPRECEDENCE, TargetBase};
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;
use genco::quote;

/// Function type item (Java `TypeFunctionItem`).
#[derive(Debug, Clone)]
pub struct TypeFunctionItem {
    base: TargetBase,
    /// Full type name (Java `fullTypeName`).
    pub full_type_name: String,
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

impl TypeFunctionItem {
    fn tokens_in<L: crate::graph::item_tokens::LangTokens>(
        &self,
        _local_data: &LocalData,
    ) -> genco::Tokens<L> {
        // Single interpolation is the StaticLiteral ->
        // Tokens<L> conversion (no generic literal ctor).
        quote!($(&self.full_type_name))
    }
}

impl GraphTargetItem for TypeFunctionItem {
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        crate::graph::item_tokens::shared_dispatch(
            crate::graph::item_tokens::shared_is_as3(self.base().dialect.as_deref(), local_data),
            || self.tokens_in::<genco_lang_as3::As3>(local_data),
            || self.tokens_in::<genco_lang_as2::As2>(local_data),
        )
    }

    fn has_return_value(&self) -> bool {
        true
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        self.clone_box()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<TypeFunctionItem>() {
            Some(other_type) => self.type_eq(other_type),
            None => false,
        }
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

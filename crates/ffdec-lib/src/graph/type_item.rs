// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.graph.TypeItem`.
//!
//! Java statics (`BOOLEAN`, `STRING`, ..., `UNBOUNDED`, `UNKNOWN`)
//! become associated functions (fresh values; Java shares mutable
//! instances). `appendTo` prints through
//! `IdentifiersDeobfuscation` (6e-93): the full printable
//! chain when the last part is in `fullyQualifiedNames`, else
//! the printed last part. Documented deviation: the port
//! `LocalData` carries no SWF reference (dropped in its
//! factory port), so `printIdentifier` receives `None` for
//! the SWF (embed-name map lookups fall back to a local map)
//! and a scratch used-deobfuscations set (tracking feeds
//! only the replacements comment, a no-op at shipped
//! defaults). The Java constructor accepting `subtypes`
//! discards it; preserved here as a documented
//! parameter-shaped absence.

use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::graph::dotted_chain::{DottedChain, java_string_hash};
use crate::graph::graph_target_item::{NOPRECEDENCE, TargetBase};
use crate::graph::item_arena::ItemArena;
use crate::graph::item_arena::ItemId;
use crate::graph::item_arena::ItemRc;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::item_tokens::shared_is_as3;
use crate::graph::model::local_data::{RenderState, SharedContext};
use crate::graph::model::unbounded_type_item::UnboundedTypeItem;
use crate::graph::simple_value::SimpleValue;

/// Type item (Java `TypeItem`).
#[derive(Debug)]
pub struct TypeItem {
    base: TargetBase,
    /// Full type name (Java `fullTypeName`).
    pub full_type_name: DottedChain,
    /// Namespace (Java `ns`).
    pub ns: Option<String>,
}

impl TypeItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut ItemArena) -> Self {
        Self {
            base: self.base.clone(),
            full_type_name: self.full_type_name.clone(),
            ns: self.ns.clone(),
        }
    }
}

impl TypeItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            base: self.base.clone(),
            full_type_name: self.full_type_name.clone(),
            ns: self.ns.clone(),
        }
    }
}

impl TypeItem {
    /// Constructs a type item from a dotted chain (Java
    /// `TypeItem(DottedChain)`).
    #[must_use]
    pub fn from_chain(full_type_name: DottedChain) -> Self {
        Self::with_ns(full_type_name, None)
    }

    /// Constructs with chain and namespace (Java
    /// `TypeItem(DottedChain, String)`).
    #[must_use]
    pub fn with_ns(full_type_name: DottedChain, ns: Option<String>) -> Self {
        Self {
            base: TargetBase::new(None, None, None, NOPRECEDENCE, None),
            full_type_name,
            ns,
        }
    }

    /// Constructs from a name string, splitting namespace suffixes
    /// (Java `TypeItem(String)`; `None` becomes the empty chain,
    /// Java's `s == null` branch).
    #[must_use]
    pub fn from_name(name: Option<&str>) -> Self {
        Self::from_chain(DottedChain::parse_with_suffix(name))
    }

    /// `BOOLEAN` type.
    #[must_use]
    pub fn boolean() -> Self {
        Self::from_chain(DottedChain::boolean())
    }

    /// `STRING` type.
    #[must_use]
    pub fn string() -> Self {
        Self::from_chain(DottedChain::string())
    }

    /// `NUMBER` type.
    #[must_use]
    pub fn number() -> Self {
        Self::from_chain(DottedChain::number())
    }

    /// `INT` type.
    #[must_use]
    pub fn int() -> Self {
        Self::from_chain(DottedChain::int())
    }

    /// `UINT` type.
    #[must_use]
    pub fn uint() -> Self {
        Self::from_chain(DottedChain::uint())
    }

    /// `UNDEFINED` type.
    #[must_use]
    pub fn undefined() -> Self {
        Self::from_chain(DottedChain::undefined())
    }

    /// `ARRAY` type.
    #[must_use]
    pub fn array() -> Self {
        Self::from_chain(DottedChain::array())
    }

    /// `UNKNOWN` type (`"--UNKNOWN--"`).
    #[must_use]
    pub fn unknown() -> Self {
        Self::from_name(Some("--UNKNOWN--"))
    }

    /// `UNBOUNDED` boxed type (Java `TypeItem.UNBOUNDED`).
    #[must_use]
    pub fn unbounded_boxed() -> ItemId {
        UnboundedTypeItem::boxed()
    }

    /// Java `equals` (same class in Java; here `TypeItem` vs
    /// `TypeItem` by namespace and full name).
    #[must_use]
    pub fn type_eq(&self, other: &TypeItem) -> bool {
        self.ns == other.ns && self.full_type_name == other.full_type_name
    }

    /// Java `hashCode()` shape (`17`-based over name and ns); kept
    /// for parity checks, not used for Rust hashing.
    #[must_use]
    pub fn hash_code(&self) -> i32 {
        let mut hash: i32 = 5;
        hash = 17 * hash + self.full_type_name.java_hash_code();
        hash = 17 * hash + self.ns.as_deref().map_or(0, java_string_hash);
        hash
    }
}

impl Hash for TypeItem {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.full_type_name.hash(state);
        self.ns.hash(state);
    }
}

impl PartialEq for TypeItem {
    fn eq(&self, other: &Self) -> bool {
        self.type_eq(other)
    }
}

impl Eq for TypeItem {}

impl SimpleValue for TypeItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}

impl TypeItem {
    fn printable_name(&self, shared: &SharedContext, state: &RenderState) -> String {
        // Java TypeItem.appendTo (TypeItem.java:168): fully
        // qualified -> printable chain, else printable last
        // identifier. `as3` is `constantsAvm2 != null` upstream.
        let as3 = shared.constants_avm2.is_some();
        let last_chain = DottedChain::parse_with_suffix(Some(self.full_type_name.get_last()));
        let mut used: HashSet<String> = HashSet::new();
        let text = if state
            .fully_qualified_names
            .iter()
            .any(|name| name == &last_chain)
        {
            self.full_type_name
                .to_printable_string(&mut used, None, as3)
        } else {
            print_identifier(None, &mut used, as3, self.full_type_name.get_last(), &[])
        };
        // Single interpolation is the StaticLiteral ->
        // Tokens<L> conversion (no generic literal ctor).
        text.clone()
    }
}

impl TypeItem {
    pub(crate) fn base(&self) -> &TargetBase {
        &self.base
    }

    pub(crate) fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.base
    }

    pub(crate) fn tokens(&self, shared: &SharedContext, state: &RenderState) -> ItemTokens {
        let name = self.printable_name(shared, state);
        if shared_is_as3(self.base().dialect.as_deref(), shared, state) {
            ItemTokens::as3_expr(ItemTokens::as3_parsed(&name))
        } else {
            ItemTokens::as2_expr(ItemTokens::as2_parsed(&name))
        }
    }

    pub(crate) fn has_return_value() -> bool {
        true
    }

    pub(crate) fn return_type(self_id: ItemId) -> ItemId {
        self_id
    }

    pub(crate) fn item_equals(&self, other: &ItemRc) -> bool {
        // Java equals: same class, namespace + full name.
        match other.as_item::<TypeItem>() {
            Some(other_type) => self.type_eq(other_type),
            None => false,
        }
    }

    pub(crate) fn arena_deep_copy(&self, arena: &mut ItemArena) -> ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    pub(crate) fn arena_shallow_copy(&self, arena: &mut ItemArena) -> ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl std::fmt::Display for TypeItem {
    /// Java `toString()` = `fullTypeName.toRawString()`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.full_type_name.to_raw_string())
    }
}

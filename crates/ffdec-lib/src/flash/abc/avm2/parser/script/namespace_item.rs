// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.avm2.parser.script.NamespaceItem`.
//!
//! Ported: fields, constructors, `equals` (name + kind),
//! `hashCode` (= 7), `isResolved`, `forceResolve`,
//! `getCpoolIndex`, `getCpoolSetIndex`, `toString`.
//! Named-blocked: `resolveCustomNs`
//! (NamespaceItem.java:140-188) needs the
//! `PropertyAVM2Item` parser/script port (still TODO
//! on the abcindexing base) for its custom-kind
//! `prop.resolve(...)` branch
//! (NamespaceItem.java:149-155); the
//! `findScriptProperty` fallback
//! (NamespaceItem.java:161-180) exists in-tree.
//!
//! Documented deviation: Java resolves through the
//! selected ABC's mutable constant pool with
//! add-if-missing semantics; in-tree pools are
//! immutable, so lookups only find existing entries
//! (absent stays unresolved / `-1`).

use std::hash::{Hash, Hasher};

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::graph::compilation_exception::CompilationException;
use crate::graph::dotted_chain::DottedChain;

/// Custom namespace kind (Java `KIND_NAMESPACE_CUSTOM`).
pub const KIND_NAMESPACE_CUSTOM: i32 = -2;
/// Namespace kind (Java `Namespace.KIND_NAMESPACE` = 8).
pub const KIND_NAMESPACE: i32 = 8;

/// Namespace item (Java `NamespaceItem`).
#[derive(Debug, Clone)]
pub struct NamespaceItem {
    /// Name (Java `name`).
    pub name: DottedChain,
    /// Kind (Java `kind`).
    pub kind: i32,
    /// Line (Java `line`).
    pub line: i32,
    /// Namespace index, -1 when unresolved (Java `nsIndex`).
    ns_index: i32,
}

impl NamespaceItem {
    /// Constructs from dotted-chain name (Java constructor).
    #[must_use]
    pub fn new(name: DottedChain, kind: i32, line: i32) -> Self {
        Self {
            name,
            kind,
            line,
            ns_index: -1,
        }
    }

    /// Constructs from a plain name (Java `String` constructor,
    /// parsed with suffix).
    #[must_use]
    pub fn from_name(name: &str, kind: i32, line: i32) -> Self {
        Self::new(DottedChain::parse_with_suffix(Some(name)), kind, line)
    }

    /// Constructs already-resolved from a namespace index (Java
    /// `nsIndex` constructor).
    #[must_use]
    pub fn from_ns_index(ns_index: i32) -> Self {
        Self {
            name: DottedChain::empty(),
            kind: 0,
            line: 0,
            ns_index,
        }
    }

    /// Namespace index, -1 when unresolved (Java `nsIndex`).
    #[must_use]
    pub fn ns_index(&self) -> i32 {
        self.ns_index
    }

    /// Whether the namespace is resolved (Java `isResolved`).
    #[must_use]
    pub fn is_resolved(&self) -> bool {
        self.ns_index > -1
    }

    /// Force-resolves the namespace in the selected
    /// ABC (Java `forceResolve`, NamespaceItem.java:69-71;
    /// lookup-only deviation, module doc).
    pub fn force_resolve(&mut self, abc_index: &AbcIndexing) {
        if let Some(abc) = abc_index.get_selected_abc() {
            self.ns_index = lookup_namespace_id(abc, self.kind, &self.name.to_raw_string());
        }
    }

    /// Constant-pool index (Java `getCpoolIndex`,
    /// NamespaceItem.java:204-216).
    pub fn get_cpool_index(
        &mut self,
        abc_index: &AbcIndexing,
    ) -> Result<i32, CompilationException> {
        if self.ns_index > -1 {
            return Ok(self.ns_index);
        }
        if self.kind == KIND_NAMESPACE || self.kind == KIND_NAMESPACE_CUSTOM {
            // Must set manually upstream.
            return Err(CompilationException::new(
                format!("Namespace \"{}\" unresolved", self.name),
                self.line,
            ));
        }
        self.force_resolve(abc_index);
        Ok(self.ns_index)
    }

    /// Namespace-set constant-pool index (Java
    /// `getCpoolSetIndex`, NamespaceItem.java:225-232;
    /// lookup-only deviation, module doc).
    pub fn get_cpool_set_index(
        abc_index: &AbcIndexing,
        namespaces: &mut [NamespaceItem],
    ) -> Result<i32, CompilationException> {
        let mut indices: Vec<u32> = Vec::with_capacity(namespaces.len());
        for namespace in namespaces {
            let index = namespace.get_cpool_index(abc_index)?;
            indices.push(u32::try_from(index).unwrap_or(u32::MAX));
        }
        let Some(abc) = abc_index.get_selected_abc() else {
            return Ok(-1);
        };
        Ok(abc
            .pool
            .ns_sets
            .iter()
            .position(|set| set == &indices)
            .map_or(-1, |pos| i32::try_from(pos).unwrap_or(i32::MAX)))
    }

    /// Java `hashCode()` (always 7).
    #[must_use]
    pub const fn java_hash_code() -> i32 {
        7
    }
}

impl PartialEq for NamespaceItem {
    /// Java `equals`: same class, equal name and kind.
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.kind == other.kind
    }
}

impl Eq for NamespaceItem {}

impl Hash for NamespaceItem {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Java hashCode() = 7 for all instances.
        state.write_i32(7);
    }
}

/// Namespace kind name (Java `Namespace.kindToStr`,
/// Namespace.java:85,114-122; `None` = Java `null`).
fn kind_to_str(kind: i32) -> Option<&'static str> {
    match kind {
        8 => Some("Namespace"),
        5 => Some("PrivateNamespace"),
        22 => Some("PackageNamespace"),
        23 => Some("PackageInternalNs"),
        24 => Some("ProtectedNamespace"),
        25 => Some("ExplicitNamespace"),
        26 => Some("StaticProtectedNs"),
        _ => None,
    }
}

impl std::fmt::Display for NamespaceItem {
    /// Java `toString` (NamespaceItem.java:106-108):
    /// `"<kindStr> <raw name>"`, with a null kind
    /// string rendered as `null` upstream.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} {}",
            kind_to_str(self.kind).unwrap_or("null"),
            self.name
        )
    }
}

/// Namespace id lookup by kind + raw name over an
/// in-tree pool (Java
/// `AVM2ConstantPool.getNamespaceId(kind, nameIndex, 0)`,
/// AVM2ConstantPool.java:807-818; `-1` when absent).
fn lookup_namespace_id(abc: &Abc, kind: i32, raw_name: &str) -> i32 {
    let name_id = abc
        .pool
        .strings
        .iter()
        .position(|entry| entry == raw_name.as_bytes());
    let Some(name_id) = name_id else {
        return -1;
    };
    abc.pool
        .namespaces
        .iter()
        .position(|(entry_kind, entry_name)| {
            i32::from(*entry_kind) == kind && *entry_name == u32::try_from(name_id).unwrap_or(0)
        })
        .map_or(-1, |pos| i32::try_from(pos).unwrap_or(i32::MAX))
}

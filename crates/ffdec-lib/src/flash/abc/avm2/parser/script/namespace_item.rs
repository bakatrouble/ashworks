// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.abc.avm2.parser.script.NamespaceItem`.
//!
//! Ported: fields, constructors, `equals` (name + kind),
//! `hashCode` (= 7), `isResolved`. Deferred to the
//! `AbcIndexing`/`AVM2ConstantPool` slices: `forceResolve`,
//! `resolveCustomNs`, `getCpoolIndex`, `getCpoolSetIndex`, and
//! `toString` (needs `Namespace.kindToStr` from the
//! `flash/abc/types/Namespace` port).

use std::hash::{Hash, Hasher};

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

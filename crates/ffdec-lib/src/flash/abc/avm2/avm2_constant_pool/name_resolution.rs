// SPDX-License-Identifier: LGPL-3.0-or-later
//! Name-resolution ports onto the in-tree ABC types:
//! FFDec `Multiname.getName` / `getNameAndCustomNamespace`
//! / `getNameWithNamespace` / `getSimpleNamespaceName` /
//! `getSimpleNamespaceKind` / `getNamespace` /
//! `getSingleNamespace` / `typeNameToStr` /
//! `getNamespaceSuffix`, `Namespace.getName` / `getRawName`
//! / `kindToPrefix`, `NamespaceSet.getNonversionedName` /
//! `getNonversionedKind`, and `ABC.findCustomNsOfMultiname`
//! (+ `findScriptOrGlobalNamespace` /
//! `findScriptPrivateNamespace` / `findClassNamespace`).
//!
//! Mapping (recorded per reuse rule): the Java (abc,
//! constants) parameter pair collapses to the adapter,
//! which wraps the same in-tree `Abc` the Java code reads
//! `abc.constants` from. Documented stand-ins, matching
//! the rest of the port until their slices land:
//! `IdentifiersDeobfuscation.printIdentifier` delegates
//! to the ported implementation (6e-93) with no SWF /
//! scratch used-set (see `printable_identifier`);
//! `DottedChain.toPrintableString` delegates likewise
//! (6e-95, SWF `None` + cloned used set — the adapter
//! has no SWF to resolve obfuscated names against); the multiname
//! `displayNamespace` flag (set only by
//! `ABC.getCollidingMultinameUsages` analysis) is not
//! represented in the in-tree pool data, so
//! `getNamespaceSuffix` is always empty; the
//! `getNameWithNamespace` cache is skipped (behaviorally
//! identical, the adapter is stateless);
//! `AbcIndexing.nsValueToName` (SWF-level global namespace
//! lookup in `findScriptOrGlobalNamespace`) returns
//! `None` until the `AbcIndexing` port lands.

use std::collections::HashSet;

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::Trait;

use crate::graph::dotted_chain::DottedChain;

use super::Avm2ConstantPool;

/// Namespace kind: Namespace (Java `Namespace.KIND_NAMESPACE`).
pub const KIND_NAMESPACE: i32 = 8;
/// Namespace kind: Private (Java `Namespace.KIND_PRIVATE`).
pub const KIND_PRIVATE: i32 = 5;
/// Namespace kind: Package (Java `Namespace.KIND_PACKAGE`).
pub const KIND_PACKAGE: i32 = 22;
/// Namespace kind: Package internal (Java
/// `Namespace.KIND_PACKAGE_INTERNAL`).
pub const KIND_PACKAGE_INTERNAL: i32 = 23;
/// Namespace kind: Protected (Java `Namespace.KIND_PROTECTED`).
pub const KIND_PROTECTED: i32 = 24;
/// Namespace kind: Explicit (Java `Namespace.KIND_EXPLICIT`).
pub const KIND_EXPLICIT: i32 = 25;
/// Namespace kind: Static protected (Java
/// `Namespace.KIND_STATIC_PROTECTED`).
pub const KIND_STATIC_PROTECTED: i32 = 26;

/// Namespace kind names/prefixes in Java order (Java
/// `Namespace.nameSpaceKinds` / `namePrefixes`).
const NAMESPACE_KINDS: [i32; 7] = [
    KIND_NAMESPACE,
    KIND_PRIVATE,
    KIND_PACKAGE,
    KIND_PACKAGE_INTERNAL,
    KIND_PROTECTED,
    KIND_EXPLICIT,
    KIND_STATIC_PROTECTED,
];
const NAMESPACE_PREFIXES: [&str; 7] = [
    "",
    "private",
    "public",
    "internal",
    "protected",
    "explicit",
    "protected",
];

/// Kind-to-prefix mapping (Java `Namespace.kindToPrefix`).
#[must_use]
pub fn namespace_kind_to_prefix(kind: i32) -> Option<&'static str> {
    NAMESPACE_KINDS
        .iter()
        .position(|candidate| *candidate == kind)
        .map(|index| NAMESPACE_PREFIXES[index])
}

/// Strips a trailing API-version mark char (Java
/// `NamespaceSet` versioning: last code point in
/// `MIN_API_MARK..=MAX_API_MARK` is dropped).
fn strip_api_mark(name: &str) -> &str {
    match name.chars().last() {
        Some(last) if (0xE000..=0xF8FF).contains(&(u32::from(last))) => {
            name.strip_suffix(last).unwrap_or(name)
        }
        _ => name,
    }
}

/// Printable identifier delegated to the
/// IdentifiersDeobfuscation port (6e-93; Java
/// `Multiname.getName` calls
/// `printIdentifier(abc.getSwf(), used, true, name)`
/// — the adapter carries no SWF and the used set
/// is shared-immutable in the port signatures, so
/// both degrade to `None`/scratch, documented in
/// the module doc).
pub(crate) fn printable_identifier(name: &str) -> String {
    let mut used: HashSet<String> = HashSet::new();
    crate::flash::identifiers_deobfuscation::print::print_identifier(
        None,
        &mut used,
        true,
        name,
        &[],
    )
}

/// Whether the trait is a namespace slot/const (Java
/// `TraitSlotConst.isNamespace` via `ValueKind.isNamespace`:
/// slot/const tag with a namespace value kind).
pub(crate) fn trait_is_namespace(trait_: &Trait) -> bool {
    matches!(trait_.tag(), 0 | 6) && matches!(trait_.value_kind, 8 | 5 | 23 | 24 | 25 | 26)
}

impl Avm2ConstantPool {
    /// Namespace kind at a pool index (Java
    /// `Namespace.kind`); 0 when out of range.
    #[must_use]
    pub fn namespace_kind(&self, index: i32) -> i32 {
        self.namespace_entry(index)
            .map_or(0, |(kind, _)| i32::from(kind))
    }

    /// Namespace name index at a pool index (Java
    /// `Namespace.name_index`); 0 when out of range.
    #[must_use]
    pub fn namespace_name_index(&self, index: i32) -> i32 {
        self.namespace_entry(index)
            .map_or(0, |(_, name)| i32::try_from(name).unwrap_or(i32::MAX))
    }

    fn namespace_entry(&self, index: i32) -> Option<(u8, u32)> {
        if index <= 0 {
            return None;
        }
        self.abc()
            .pool
            .namespaces
            .get(usize::try_from(index).ok()?)
            .copied()
    }

    /// Raw namespace name (Java `Namespace.getRawName`);
    /// empty when the name index is 0 or missing.
    #[must_use]
    pub fn namespace_raw_name(&self, index: i32) -> String {
        let name_index = self.namespace_name_index(index);
        if name_index == 0 {
            String::new()
        } else {
            self.get_string(name_index)
        }
    }

    /// Namespace name chain (Java `Namespace.getName` via
    /// `AVM2ConstantPool.getDottedChain`); empty chain when
    /// the name index is 0 or missing.
    #[must_use]
    pub fn namespace_name(&self, index: i32) -> DottedChain {
        let name_index = self.namespace_name_index(index);
        if name_index == 0 {
            DottedChain::empty()
        } else {
            DottedChain::parse_no_suffix(Some(&self.get_string(name_index)))
        }
    }

    /// Namespace-set members (Java
    /// `NamespaceSet.namespaces`); empty when missing.
    #[must_use]
    pub fn namespace_set(&self, index: i32) -> &[u32] {
        if index <= 0 {
            return &[];
        }
        match usize::try_from(index)
            .ok()
            .and_then(|idx| self.abc().pool.ns_sets.get(idx))
        {
            Some(set) => set,
            None => &[],
        }
    }

    /// Namespace-set index of a multiname (Java
    /// `multiname.namespace_set_index`); 0 when the kind
    /// has none (in-tree L kinds have no name either).
    #[must_use]
    pub fn multiname_namespace_set_index(&self, index: i32) -> i32 {
        match self.get_multiname(index) {
            Some(
                Multiname::Multiname { ns_set, .. }
                | Multiname::MultinameA { ns_set, .. }
                | Multiname::MultinameL { ns_set }
                | Multiname::MultinameLA { ns_set },
            ) => i32::try_from(*ns_set).unwrap_or(i32::MAX),
            _ => 0,
        }
    }

    /// Multiname name index with Java `-1` for the
    /// name-less L kinds (Java `name_index` field).
    #[must_use]
    pub fn multiname_name_index_or_minus_one(&self, index: i32) -> i32 {
        match self.get_multiname(index) {
            Some(Multiname::MultinameL { .. } | Multiname::MultinameLA { .. }) => -1,
            _ => self.multiname_name_index(index),
        }
    }

    /// Whether a multiname has its own namespace (Java
    /// `hasOwnNamespace`: QName/QNameA).
    #[must_use]
    pub fn multiname_has_own_namespace(&self, index: i32) -> bool {
        matches!(
            self.get_multiname(index),
            Some(Multiname::QName { .. } | Multiname::QNameA { .. })
        )
    }

    /// Whether a multiname has its own namespace set
    /// (Java `hasOwnNamespaceSet`).
    #[must_use]
    pub fn multiname_has_own_namespace_set(&self, index: i32) -> bool {
        matches!(
            self.get_multiname(index),
            Some(
                Multiname::Multiname { .. }
                    | Multiname::MultinameA { .. }
                    | Multiname::MultinameL { .. }
                    | Multiname::MultinameLA { .. }
            )
        )
    }

    /// Own namespace of a multiname as `(kind, name_index)`
    /// (Java `getNamespace`); `None` when absent.
    #[must_use]
    pub fn multiname_namespace(&self, index: i32) -> Option<(i32, i32)> {
        let ns_index = self.multiname_namespace_index(index);
        if ns_index == 0 {
            return None;
        }
        let kind = self.namespace_kind(ns_index);
        Some((kind, self.namespace_name_index(ns_index)))
    }

    /// Single effective namespace as `(kind, name_index)`
    /// (Java `getSingleNamespace`): the sole ns-set member
    /// for one-ns multinames, else the own namespace.
    #[must_use]
    pub fn multiname_single_namespace(&self, index: i32) -> Option<(i32, i32)> {
        if self.multiname_is_one_ns(index) {
            let set_index = self.multiname_namespace_set_index(index);
            let first = self.namespace_set(set_index).first().copied()?;
            let ns_index = i32::try_from(first).unwrap_or(i32::MAX);
            Some((
                self.namespace_kind(ns_index),
                self.namespace_name_index(ns_index),
            ))
        } else {
            self.multiname_namespace(index)
        }
    }

    /// Whether a multiname is a namespace-set multiname
    /// with exactly one namespace (Java
    /// `isMULTINAMEwithOneNs`).
    #[must_use]
    pub fn multiname_is_one_ns(&self, index: i32) -> bool {
        matches!(
            self.get_multiname(index),
            Some(
                Multiname::Multiname { .. }
                    | Multiname::MultinameL { .. }
                    | Multiname::MultinameLA { .. }
            )
        ) && self
            .namespace_set(self.multiname_namespace_set_index(index))
            .len()
            == 1
    }

    /// Namespace suffix (Java `getNamespaceSuffix`); the
    /// `displayNamespace` flag is not represented in the
    /// in-tree data (see module doc), so always empty.
    #[must_use]
    pub fn multiname_namespace_suffix(&self, _index: i32) -> String {
        String::new()
    }

    /// Nonversioned namespace-set name (Java
    /// `NamespaceSet.getNonversionedName`); `None` when
    /// the set does not agree on one name.
    #[must_use]
    pub fn namespace_set_nonversioned_name(&self, set_index: i32) -> Option<DottedChain> {
        let mut names: HashSet<String> = HashSet::new();
        for member in self.namespace_set(set_index) {
            let member_index = i32::try_from(*member).unwrap_or(i32::MAX);
            let raw = self.namespace_raw_name(member_index);
            if raw.is_empty() {
                names.insert(raw);
            } else {
                names.insert(strip_api_mark(&raw).to_string());
            }
        }
        if names.len() != 1 {
            return None;
        }
        let name = names.into_iter().next().unwrap_or_default();
        Some(DottedChain::parse_no_suffix(Some(&name)))
    }

    /// Nonversioned namespace-set kind (Java
    /// `NamespaceSet.getNonversionedKind`); 0 when the set
    /// does not agree on one name/kind.
    #[must_use]
    pub fn namespace_set_nonversioned_kind(&self, set_index: i32) -> i32 {
        let mut names: HashSet<String> = HashSet::new();
        let mut kinds: HashSet<i32> = HashSet::new();
        for member in self.namespace_set(set_index) {
            let member_index = i32::try_from(*member).unwrap_or(i32::MAX);
            kinds.insert(self.namespace_kind(member_index));
            let raw = self.namespace_raw_name(member_index);
            if raw.is_empty() {
                names.insert(raw);
            } else {
                names.insert(strip_api_mark(&raw).to_string());
            }
        }
        if names.len() != 1 || kinds.len() != 1 {
            return 0;
        }
        kinds.into_iter().next().unwrap_or_default()
    }

    /// Simple namespace name (Java
    /// `getSimpleNamespaceName`).
    #[must_use]
    pub fn multiname_simple_namespace_name(&self, index: i32) -> Option<DottedChain> {
        if self.multiname_has_own_namespace(index) {
            let ns_index = self.multiname_namespace_index(index);
            if ns_index == 0 {
                return Some(DottedChain::empty());
            }
            return Some(self.namespace_name(ns_index));
        }
        if self.multiname_has_own_namespace_set(index) {
            let set_index = self.multiname_namespace_set_index(index);
            // Java returns null for a missing set; an
            // empty/missing in-tree set agrees on no name.
            return self.namespace_set_nonversioned_name(set_index);
        }
        None
    }

    /// Simple namespace kind (Java
    /// `getSimpleNamespaceKind`); 0 when none.
    #[must_use]
    pub fn multiname_simple_namespace_kind(&self, index: i32) -> i32 {
        if self.multiname_has_own_namespace(index) {
            let ns_index = self.multiname_namespace_index(index);
            if ns_index == 0 {
                return 0;
            }
            return self.namespace_kind(ns_index);
        }
        if self.multiname_has_own_namespace_set(index) {
            let set_index = self.multiname_namespace_set_index(index);
            if self.namespace_set(set_index).is_empty() {
                return 0;
            }
            return self.namespace_set_nonversioned_kind(set_index);
        }
        0
    }

    pub(crate) fn namespace_name_by_name_index(&self, name_index: i32) -> DottedChain {
        if name_index == 0 {
            DottedChain::empty()
        } else {
            DottedChain::parse_no_suffix(Some(&self.get_string(name_index)))
        }
    }
}

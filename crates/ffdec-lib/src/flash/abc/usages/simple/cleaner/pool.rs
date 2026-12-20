// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constant-pool rebuild of `ABCCleaner`
//! (Java pool copy loop, ABCCleaner.java:243-316;
//! split of the `cleaner` module for the layout limit).

use std::collections::HashSet;

use ash_abc_core::constant_pool::{ConstantPool, Multiname};
use ash_abc_core::structured::Abc;

use super::ItemKind;
use super::NotReferencedMap;

/// Kept entries of one pool section in ascending
/// order (Java `addX` loops skipping unreferenced
/// indices, ABCCleaner.java:244-315).
fn kept<T: Clone>(section: &[T], not_referenced: &HashSet<i32>) -> Vec<T> {
    section
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(pos, _)| !not_referenced.contains(&i32::try_from(*pos).unwrap_or(i32::MAX)))
        .map(|(_, entry)| entry.clone())
        .collect()
}

/// One rebuilt section: dummy at index 0 plus kept
/// entries, or the section unchanged when its kind
/// was absent from the detector map (Java would
/// dereference a missing entry; in-tree sections for
/// detector-initialized kinds always rebuild).
fn rebuild_section<T: Clone>(
    section: &[T],
    dummy: T,
    not_referenced: Option<&HashSet<i32>>,
) -> Vec<T> {
    match not_referenced {
        Some(not) => {
            let mut rebuilt = vec![dummy];
            rebuilt.extend(kept(section, not));
            rebuilt
        }
        None => section.to_vec(),
    }
}

/// Rebuilds the constant pool without unreferenced
/// entries (Java `newCpool` copy loops,
/// ABCCleaner.java:243-316). Index-0 dummies match
/// the in-tree decoder (`ConstantPool::decode`).
/// Float/float4 have no in-tree pool sections and
/// are skipped (documented); upstream float4
/// support is always false (ABC.java:929-931).
pub fn rebuild_pool(abc: &mut Abc, not_referenced: &NotReferencedMap) {
    let get = |kind: ItemKind| not_referenced.get(&kind);
    let ints = rebuild_section(&abc.pool.ints, 0, get(ItemKind::Int));
    let uints = rebuild_section(&abc.pool.uints, 0, get(ItemKind::Uint));
    let doubles = rebuild_section(&abc.pool.doubles, 0, get(ItemKind::Double));
    let decimals = match (&abc.pool.decimals, get(ItemKind::Decimal)) {
        (Some(old), Some(not)) => {
            let mut rebuilt = vec![[0_u8; 16]];
            rebuilt.extend(kept(old, not));
            Some(rebuilt)
        }
        (old, _) => old.clone(),
    };
    let strings = rebuild_section(&abc.pool.strings, Vec::new(), get(ItemKind::String));
    let namespaces = rebuild_section(
        &abc.pool.namespaces,
        (0_u8, 0_u32),
        get(ItemKind::Namespace),
    );
    let ns_sets = rebuild_section(&abc.pool.ns_sets, Vec::new(), get(ItemKind::NamespaceSet));
    let multinames = rebuild_section(
        &abc.pool.multinames,
        Multiname::QName { ns: 0, name: 0 },
        get(ItemKind::Multiname),
    );
    abc.pool = ConstantPool {
        ints,
        uints,
        doubles,
        decimals,
        strings,
        namespaces,
        ns_sets,
        multinames,
    };
}

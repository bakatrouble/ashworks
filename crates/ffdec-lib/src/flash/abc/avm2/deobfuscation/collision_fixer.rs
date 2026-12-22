// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AbcMultiNameCollisionFixer.java`:
//! renames colliding multinames by appending the
//! namespace index. Java-filed under
//! `flash/abc/avm2/deobfuscation`.
//!
//! Documented deviations:
//! - Only the per-ABC entry is ported; the SWF-wide
//!   entry (and its parent-tag `setModified`) needs
//!   the SWF abc list, a sibling surface.
//! - Colliding indices iterate in index order (Java
//!   `HashSet` order is unspecified upstream too).
//! - String creation appends to the in-tree pool
//!   when absent (Java `getStringId(name, true)`).

use std::collections::{BTreeSet, HashSet};

use ash_abc_core::constant_pool::Multiname;
use ash_abc_core::structured::Abc;

use crate::flash::abc::usages::get_colliding_multiname_usages;
use crate::flash::abc::usages::multinames::MultinameUsage;
use crate::flash::helpers::utf8_helper::utf8_decode;

/// Multiname string at an index (`Utf8Helper.decode`, as
/// elsewhere in the port's pool adapters).
fn pool_string(abc: &Abc, index: u32) -> String {
    abc.pool
        .strings
        .get(usize::try_from(index).unwrap_or(usize::MAX))
        .map_or_else(String::new, |bytes| utf8_decode(bytes))
}

/// String id, creating the entry when absent (Java
/// `getStringId(name, true)`).
fn get_or_create_string_id(abc: &mut Abc, name: &str) -> u32 {
    if let Some(index) = abc
        .pool
        .strings
        .iter()
        .position(|entry| entry == name.as_bytes())
    {
        return u32::try_from(index).unwrap_or(u32::MAX);
    }
    abc.pool.strings.push(name.as_bytes().to_vec());
    u32::try_from(abc.pool.strings.len() - 1).unwrap_or(u32::MAX)
}

/// Existing string id, `-1` when absent (Java
/// `getStringId(name, false)`).
fn find_string_id(abc: &Abc, name: &str) -> i32 {
    abc.pool
        .strings
        .iter()
        .position(|entry| entry == name.as_bytes())
        .map_or(-1, |index| i32::try_from(index).unwrap_or(i32::MAX))
}

/// Name field of a multiname, when it has its own
/// name (Java `hasOwnName`).
fn own_name(multiname: &Multiname) -> Option<u32> {
    match multiname {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name }
        | Multiname::RTQNameA { name }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. } => Some(*name),
        _ => None,
    }
}

/// Namespace index of an own-namespace multiname.
fn own_namespace(multiname: &Multiname) -> Option<u32> {
    match multiname {
        Multiname::QName { ns, .. } | Multiname::QNameA { ns, .. } => Some(*ns),
        _ => None,
    }
}

/// Sets the name field (Java `multiName.name_index =`).
fn set_name(multiname: &mut Multiname, name_index: u32) {
    match multiname {
        Multiname::QName { name, .. }
        | Multiname::QNameA { name, .. }
        | Multiname::RTQName { name }
        | Multiname::RTQNameA { name }
        | Multiname::Multiname { name, .. }
        | Multiname::MultinameA { name, .. } => *name = name_index,
        _ => {}
    }
}

/// Fixes collisions of multinames in an ABC
/// (Java `fixCollisions(ABC)`,
/// AbcMultiNameCollisionFixer.java:64-123).
/// Returns the number of renamed multinames.
pub fn fix_collisions_abc(abc: &mut Abc) -> i32 {
    let colliding_usages = get_colliding_multiname_usages(abc);
    let colliding_indices: BTreeSet<usize> = colliding_usages
        .iter()
        .map(MultinameUsage::multiname_index)
        .collect();
    let mut new_names: HashSet<String> = HashSet::new();
    let mut ret: i32 = 0;
    for &index in &colliding_indices {
        let Some(multiname) = abc.pool.multinames.get(index).cloned() else {
            continue;
        };
        let namespace = own_namespace(&multiname).unwrap_or(0);
        let Some(name_field) = own_name(&multiname) else {
            ret += 1;
            continue;
        };
        let old_name = pool_string(abc, name_field);
        let selected_base = format!("{old_name}_{namespace}");
        let mut selected_name = selected_base.clone();
        let mut cnt: i32 = 0;
        while !new_names.contains(&selected_name) && find_string_id(abc, &selected_name) > -1 {
            cnt += 1;
            selected_name = format!("{selected_base}_{cnt}");
        }
        new_names.insert(selected_name.clone());
        let new_name_index = get_or_create_string_id(abc, &selected_name);
        if let Some(slot) = abc.pool.multinames.get_mut(index) {
            set_name(slot, new_name_index);
        }

        // Related non-colliding names with the same
        // name and namespace follow (Java second loop).
        let count = abc.pool.multinames.len();
        for other_index in 1..count {
            if colliding_indices.contains(&other_index) {
                continue;
            }
            let Some(other) = abc.pool.multinames.get(other_index).cloned() else {
                continue;
            };
            let Some(other_name) = own_name(&other) else {
                continue;
            };
            let related = if let Some(other_ns) = own_namespace(&other) {
                other_ns == namespace && pool_string(abc, other_name) == old_name
            } else if matches!(
                other,
                Multiname::Multiname { .. } | Multiname::MultinameA { .. }
            ) {
                // NamespaceSet with only this one namespace.
                let ns_set = match &other {
                    Multiname::Multiname { ns_set, .. } | Multiname::MultinameA { ns_set, .. } => {
                        *ns_set
                    }
                    _ => u32::MAX,
                };
                let set = abc
                    .pool
                    .ns_sets
                    .get(usize::try_from(ns_set).unwrap_or(usize::MAX));
                set.is_some_and(|set| set.len() == 1 && set[0] == namespace)
                    && pool_string(abc, other_name) == old_name
            } else {
                false
            };
            if related {
                if let Some(slot) = abc.pool.multinames.get_mut(other_index) {
                    set_name(slot, new_name_index);
                }
                ret += 1;
            }
        }
        ret += 1;
    }
    ret
}

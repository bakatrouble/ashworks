//! Sorted external-class views for the generate key (slice 12).
//!
//! `external_hash` used to collect + sort the merged cross-unit
//! class table on every unit's key computation. The sorted views
//! below are built once per shared `Arc<ExternalClasses>` (the
//! parallel generate sweep clones one Arc to every unit) and fed
//! in exactly the order the old per-unit sorts produced, so the
//! hashed byte stream — and therefore every cache key — is
//! unchanged. The FNV feed itself stays per-unit: its state
//! depends on the unit-specific bytes hashed before this section,
//! so only the repeated sorting is memoizable byte-identically.

use std::collections::HashSet;

use ash_abc_emit::emitter::ExternalClasses;

use crate::cache_hash::Hash64;

/// Held (table, sorted views) pair for the per-compile memo.
pub(crate) type ExternalMemo = (std::sync::Arc<ExternalClasses>, SortedExternal);

/// One merged external-class table with every map/set pre-sorted
/// into the order `external_hash` historically fed them.
#[derive(Debug)]
pub(crate) struct SortedExternal {
    dynamic: Vec<String>,
    interfaces: Vec<String>,
    members: Vec<(String, Vec<String>)>,
    bases: Vec<(String, Option<String>)>,
    iface_bases: Vec<(String, Vec<String>)>,
}

fn sorted_texts(values: &HashSet<String>) -> Vec<String> {
    let mut sorted: Vec<String> = values.iter().cloned().collect();
    sorted.sort_unstable();
    sorted
}

/// Build the sorted view of one merged external-class table.
pub(crate) fn sorted_external(ext: &ExternalClasses) -> SortedExternal {
    let mut members: Vec<(String, Vec<String>)> = ext
        .members
        .iter()
        .map(|(name, set)| (name.clone(), sorted_texts(set)))
        .collect();
    members.sort_by(|a, b| a.0.cmp(&b.0));
    let mut bases: Vec<(String, Option<String>)> = ext
        .bases
        .iter()
        .map(|(name, base)| (name.clone(), base.clone()))
        .collect();
    bases.sort_by(|a, b| a.0.cmp(&b.0));
    let mut iface_bases: Vec<(String, Vec<String>)> = ext
        .iface_bases
        .iter()
        .map(|(name, list)| (name.clone(), list.clone()))
        .collect();
    iface_bases.sort_by(|a, b| a.0.cmp(&b.0));
    SortedExternal {
        dynamic: sorted_texts(&ext.dynamic),
        interfaces: sorted_texts(&ext.interfaces),
        members,
        bases,
        iface_bases,
    }
}

fn feed_texts(hash: &mut Hash64, values: &[String]) {
    hash.count(u64::try_from(values.len()).unwrap_or(u64::MAX));
    for value in values {
        hash.text(value);
    }
}

/// Feed one pre-sorted external view into `hash`, byte-identical
/// to the former per-unit `external_hash` sequence.
pub(crate) fn feed_external(hash: &mut Hash64, ext: &SortedExternal) {
    feed_texts(hash, &ext.dynamic);
    feed_texts(hash, &ext.interfaces);
    hash.count(u64::try_from(ext.members.len()).unwrap_or(u64::MAX));
    for (name, members) in &ext.members {
        hash.text(name);
        feed_texts(hash, members);
    }
    hash.count(u64::try_from(ext.bases.len()).unwrap_or(u64::MAX));
    for (name, base) in &ext.bases {
        hash.text(name);
        hash.opt_text(base.as_ref());
    }
    hash.count(u64::try_from(ext.iface_bases.len()).unwrap_or(u64::MAX));
    for (name, list) in &ext.iface_bases {
        hash.text(name);
        for base in list {
            hash.text(base);
        }
    }
}

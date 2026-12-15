//! Java `HashSet<String>` iteration order simulation (the sets
//! `CULinkable` builds for the `DependencyWalker` edges,
//! `CULinkable.java:42-47,122-124`): Java 8 `HashMap` with default
//! capacity 16 and load factor 0.75 — resize doubles the table once
//! size exceeds the threshold, bucket chains append at the tail and
//! split lo/hi on resize. Tolerance: a bin reaching 8 entries
//! treeifies in Java 8 (cap ≥ 64; iteration then sorts by hash) —
//! the chain model here may differ in that rare case.

use std::collections::HashSet;

/// Java `String.hashCode` over UTF-16 code units.
fn java_string_hash(s: &str) -> u32 {
    let mut h: u32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    h
}

/// Java 8 `HashMap` spread: `h ^ (h >>> 16)`.
fn java_spread(h: u32) -> u32 {
    h ^ (h >> 16)
}

/// Iteration order of a Java `HashSet<String>` built by inserting
/// `names` in order.
pub(crate) fn java_hashset_order(names: &[String]) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let (mut buckets, mut cap, mut threshold, mut size): (Vec<Vec<String>>, usize, usize, usize) =
        (Vec::new(), 0, 0, 0);
    for name in names {
        if !seen.insert(name.as_str()) {
            continue;
        }
        if cap == 0 {
            cap = 16;
            threshold = cap * 3 / 4;
            buckets = vec![Vec::new(); cap];
        }
        let idx = (java_spread(java_string_hash(name)) as usize) & (cap - 1);
        buckets[idx].push(name.clone());
        size += 1;
        if size > threshold {
            let oldcap = cap;
            cap *= 2;
            threshold = cap * 3 / 4;
            let mut next: Vec<Vec<String>> = vec![Vec::new(); cap];
            for (b, chain) in buckets.into_iter().enumerate() {
                for key in chain {
                    let bit = (java_spread(java_string_hash(&key)) as usize) & oldcap;
                    next[b + bit].push(key);
                }
            }
            buckets = next;
        }
    }
    buckets.into_iter().flatten().collect()
}

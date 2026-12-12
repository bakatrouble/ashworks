//! Java `HashSet<String>` iteration order for `external-defs`.
//!
//! `DependencyWalker.dump` prints `<ext>`/`<missing>` by walking
//! `LinkState.extdefs` / `unresolved`, both plain `java.util.HashSet`s, so
//! the report order is the JDK8 `HashMap` bucket walk — not insertion,
//! not lexical. The blessed fingerprints pin that order, so the port has
//! to reproduce it:
//!
//! - `String.hashCode()`: `h = 31*h + utf16_unit`, wrapping `i32`.
//! - spread: `h ^ (h >>> 16)` (`HashMap.hash`).
//! - bucket: `spread & (capacity - 1)`; capacity is the smallest power of
//!   two ≥ 16 whose 0.75 load factor still holds the set.
//! - iteration: buckets `0..capacity`, each bucket in insertion order
//!   (`HashMap` appends at the tail; treeification needs >8 same-bucket
//!   entries, which never happens for short class names).
//!
//! Within-bucket order is the insertion order of the set the reference
//! built; the port cannot observe that sequence, so callers keep their
//! own order as the tiebreak. Collisions among printed externs are rare
//! (and absent from every measured report), so the bucket key carries the
//! order.

/// `java.lang.String.hashCode()` over UTF-16 code units (wrapping `i32`).
#[must_use]
pub fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    h
}

fn spread(hash: i32) -> u32 {
    let h = hash.cast_unsigned();
    h ^ (h >> 16)
}

/// `HashMap` table capacity for a set of `size` entries (start 16, double
/// while the 0.75 load factor would be exceeded).
#[must_use]
pub fn hashset_capacity(size: usize) -> usize {
    let mut cap: usize = 16;
    while size > (cap / 4) * 3 {
        cap *= 2;
    }
    cap
}

/// Reorder `ids` into JDK8 `HashSet` iteration order for a set of
/// `universe_size` entries. Stable: equal buckets keep the caller's order.
#[must_use]
pub fn hashset_order(ids: Vec<String>, universe_size: usize) -> Vec<String> {
    let cap = hashset_capacity(universe_size.max(ids.len()));
    let mask = u32::try_from(cap - 1).unwrap_or(u32::MAX);
    let mut keyed: Vec<(u32, String)> = ids
        .into_iter()
        .map(|id| ((spread(java_string_hash(&id)) & mask), id))
        .collect();
    keyed.sort_by_key(|(bucket, _)| *bucket);
    keyed.into_iter().map(|(_, id)| id).collect()
}

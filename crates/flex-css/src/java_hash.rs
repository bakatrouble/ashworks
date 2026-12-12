//! JDK8 `HashMap` iteration order over string keys.
//!
//! The reference CSS codegen collects `ClassReference` imports into a
//! Java `HashSet`, so generated import blocks follow bucket order
//! (capacity 16, load factor 0.75, spread `h ^ (h >>> 16)`, tail
//! insertion, order-preserving doubling resize), not first-seen order.
//! Same model as `flex_media::hashmap_iteration_order`, duplicated here
//! because `flex-css` sits below `flex-media` in the crate graph.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java HashMap model: wrapping i32 sums and small-table sizing; indices stay far below u32::MAX"
)]

/// `java.lang.String.hashCode()`: `s[0]*31^(n-1) + ... + s[n-1]` over
/// UTF-16 code units, wrapping `i32`.
#[must_use]
pub fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    h
}

/// Indices into `keys` (insertion order) in JDK8 `HashMap` iteration
/// order.
#[must_use]
pub fn hashmap_iteration_order(keys: &[String]) -> Vec<usize> {
    fn spread(h: i32) -> u32 {
        let h = h.cast_unsigned();
        h ^ (h >> 16)
    }
    let mut cap: usize = 16;
    let mut table: Vec<Vec<usize>> = vec![Vec::new(); cap];
    let mut threshold = cap * 3 / 4;
    for (i, key) in keys.iter().enumerate() {
        if i >= threshold {
            let new_cap = cap * 2;
            let mut new_table: Vec<Vec<usize>> = vec![Vec::new(); new_cap];
            for bucket in &table {
                let mut lo = Vec::new();
                let mut hi = Vec::new();
                for &idx in bucket {
                    let h = spread(java_string_hash(&keys[idx]));
                    if (h as usize) & cap == 0 {
                        lo.push(idx);
                    } else {
                        hi.push(idx);
                    }
                }
                for side in [lo, hi] {
                    if side.is_empty() {
                        continue;
                    }
                    let target =
                        (spread(java_string_hash(&keys[side[0]])) as usize) & (new_cap - 1);
                    debug_assert!(new_table[target].is_empty());
                    new_table[target] = side;
                }
            }
            table = new_table;
            cap = new_cap;
            threshold = cap * 3 / 4;
        }
        let h = spread(java_string_hash(key));
        table[(h as usize) & (cap - 1)].push(i);
    }
    let mut order = Vec::with_capacity(keys.len());
    for bucket in &table {
        order.extend(bucket.iter().copied());
    }
    order
}

/// `Math.abs(int)` semantics: `i32::MIN` maps to itself.
#[must_use]
pub fn java_abs(hash: i32) -> i32 {
    if hash == i32::MIN {
        i32::MIN
    } else {
        hash.abs()
    }
}

/// `HashMap<String, String>.hashCode()`: wrapping sum of
/// `key.hashCode() ^ value.hashCode()` over the entries.
#[must_use]
pub fn attrs_hash(entries: &[(&str, &str)]) -> i32 {
    let mut h: i32 = 0;
    for (k, v) in entries {
        h = h.wrapping_add(java_string_hash(k) ^ java_string_hash(v));
    }
    h
}

/// `AtEmbed.createMangledName(String name, int hash)`: scrub to
/// `[A-Za-z0-9]` after appending `'_' + Math.abs(hash)`.
#[must_use]
pub fn create_mangled_name(base: &str, hash: i32) -> String {
    let scrubbed: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("{scrubbed}_{}", java_abs(hash))
}

/// Mangled `_embed_css_…` variable name for a CSS `Embed` whose args the
/// compiler already resolved (`_resolvedSource` present): the
/// `AtEmbed.createResolved` name without the `_class` carrier prefix
/// (mirrors `flex_media::class_embed_css_name`).
#[must_use]
pub fn embed_css_var_name(attrs: &[(&str, &str)], resolved_source: &str) -> Option<String> {
    let get = |key: &str| attrs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let symbol = get("symbol")?;
    let original = get("original").unwrap_or_else(|| get("source").unwrap_or_default());
    let source = get("source").unwrap_or_default();
    let hash = attrs_hash(&[
        ("source", source),
        ("symbol", symbol),
        ("original", original),
        ("_resolvedSource", resolved_source),
    ]);
    let base = format!(
        "_embed_css_{original}_{}_{symbol}",
        java_string_hash(resolved_source)
    );
    Some(create_mangled_name(&base, hash))
}

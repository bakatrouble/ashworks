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

/// Indices into `keys` in JDK8 `HashMap` iteration order when the
/// map actually holds `total` entries (only `keys` are being
/// ordered): the final capacity is sized by `total` (the reference
/// builds its embed map over the whole sheet, then emits a filtered
/// subset — at true capacity the subset's buckets separate where
/// the subset-only simulation collides). Bucket = `spread(hash) &
/// (final_cap - 1)`; within a bucket, insertion order (stable).
#[must_use]
pub fn hashmap_iteration_order_sized(keys: &[String], total: usize) -> Vec<usize> {
    fn spread(h: i32) -> u32 {
        let h = h.cast_unsigned();
        h ^ (h >> 16)
    }
    let mut cap: usize = 16;
    while total > cap * 3 / 4 {
        cap *= 2;
    }
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|&i| (spread(java_string_hash(&keys[i])) as usize) & (cap - 1));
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

/// Mangled `_embed_css_…` variable name for an unresolved CSS
/// declaration `Embed(…)` (`AtEmbed.createResolved`, prefix
/// `_embed_css_`), given the absolute resolved source path the Java
/// `PathResolver` would produce. The hash map is rebuilt exactly as
/// Java builds `values`: the tokenize step puts `original`,
/// `_resolvedSource`, and `source` (all the resolved name where
/// applicable), a `#symbol` suffix or a second positional arg puts
/// `symbol` (or `mimeType` when the second positional names a MIME
/// type), and remaining named args copy in only when their key is
/// absent. The suffixed source path never exists on disk, so the
/// `file.hashCode()` xor term in `createMangledName` is zero.
#[must_use]
pub fn embed_css_declaration_var_name(
    attrs: &[(String, String)],
    resolved_source: &str,
) -> Option<String> {
    let raw_source = attrs
        .iter()
        .find(|(k, _)| k == "source")
        .map(|(_, v)| v.clone())?;
    let (truncated, hash_symbol) = match raw_source.split_once('#') {
        Some((path, symbol)) => (path.to_string(), Some(symbol.to_string())),
        None => (raw_source.clone(), None),
    };
    let mut entries: Vec<(String, String)> = vec![
        ("original".to_string(), truncated.clone()),
        ("_resolvedSource".to_string(), resolved_source.to_string()),
        ("source".to_string(), resolved_source.to_string()),
    ];
    let put = |key: &str, value: &str, entries: &mut Vec<(String, String)>| {
        if let Some(existing) = entries.iter_mut().find(|(k, _)| k == key) {
            existing.1 = value.to_string();
        } else {
            entries.push((key.to_string(), value.to_string()));
        }
    };
    // Second positional arg (recorded as `symbol` by `embed_args`):
    // Java routes it to `mimeType` when it names a known MIME type.
    let second_positional = attrs
        .iter()
        .find(|(k, _)| k == "symbol")
        .map(|(_, v)| v.clone());
    if let Some(second) = &second_positional {
        let key = if second.contains('/') {
            "mimeType"
        } else {
            "symbol"
        };
        put(key, second, &mut entries);
    }
    if let Some(symbol) = &hash_symbol {
        put("symbol", symbol, &mut entries);
    }
    for (key, value) in attrs {
        if key == "source" || key == "symbol" {
            continue;
        }
        if !entries.iter().any(|(k, _)| k == key) {
            entries.push((key.clone(), value.clone()));
        }
    }
    let pairs: Vec<(&str, &str)> = entries
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let hash = attrs_hash(&pairs);
    let base = format!(
        "_embed_css_{truncated}_{}",
        java_string_hash(resolved_source)
    );
    Some(create_mangled_name(&base, hash))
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

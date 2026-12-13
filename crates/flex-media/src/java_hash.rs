#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "Java HashMap model: wrapping i32 sums and small-table float sizing; table indices stay far below u32::MAX"
)]
//! Java-compat string hashing for generated embed class names.
//!
//! Ports the two hash functions behind `AtEmbed.createMangledName`
//! (`modules/compiler/.../mxml/rep/AtEmbed.java`) and `EmbedEvaluator`
//! (`modules/compiler/.../as3/EmbedEvaluator.java`):
//!
//! - `java_string_hash`: `java.lang.String.hashCode()`
//!   (`h = 31*h + ch` over UTF-16 code units, wrapping `i32`).
//! - `attrs_hash`: `java.util.HashMap<String,String>.hashCode()` — the sum
//!   (wrapping) of `key.hashCode() ^ value.hashCode()` over the embed
//!   attribute map.
//! - `create_mangled_name` / `class_embed_css_name`: the
//!   `buf + '_' + Math.abs(hash)` + `[^A-Za-z0-9] -> _` scrub.
//!
//! Reference values (from `tests/blessed/cases/*/link-report.xml`):
//!
//! - `ASSETS_SWF_SOURCE_HASH = 298482229` — the bless machine's
//!   `VirtualFile(LocalFile).hashCode()`, i.e. `getName().hashCode()`, of the
//!   resolved `Assets.swf`: the `"_" + transcoderSource.hashCode()` segment
//!   appended for CSS embeds at `AtEmbed.java:210-213`. The value is
//!   machine-specific (the Java hashCode of that machine's absolute canonical
//!   path) and cannot be derived in this repo. It is kept only as the default
//!   input to the name generator; parity ignores it, because the comparator
//!   masks this name segment by pattern
//!   (`golden_harness::normalize::mask_assets_swf_source_hash`). Verified:
//!   with this constant, the attribute hashes below reproduce all five
//!   blessed `_class_embed_css_*` names byte-exact (see
//!   `blessed_css_names_match`).
//! - `Embed("Assets.swf", symbol)` attribute maps at hash time are
//!   `{source: <resolved>, symbol: <symbol>, original: "Assets.swf",
//!   _resolvedSource: <resolved>}` (see `AtEmbed.tokenizeAndResolveSource`);
//!   only the hashes of the resolved path enter, so the constant above is
//!   sufficient.

/// `java.lang.String.hashCode()`: `s[0]*31^(n-1) + ... + s[n-1]`, over
/// UTF-16 code units with wrapping `i32` arithmetic.
#[must_use]
pub fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(i32::from(unit));
    }
    h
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
/// `java_string_hash(key) ^ java_string_hash(value)`.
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

/// Default resolved-source hash for [`class_embed_css_name`]: the bless
/// machine's `VirtualFile.hashCode()` of `Assets.swf` (see module docs).
/// Machine-specific — the Java hashCode of that machine's absolute canonical
/// path — and not derivable here. It is **not used for parity**: the comparator
/// masks this segment of the generated name by pattern, ignoring its digits.
pub const ASSETS_SWF_SOURCE_HASH: i32 = 298_482_229;

/// Full generated class name for a CSS
/// `Embed(source="Assets.swf", symbol="<symbol>")` asset, e.g.
/// `_class_embed_css_Assets_swf_298482229_mx_skins_cursor_BusyCursor_827079503`.
///
/// Mirrors `AtEmbed.createResolved` with prefix `"_embed_css_"` (which appends
/// `"_" + resolvedSource.hashCode()` to the source value) followed by
/// `EmbedEvaluator`'s `"_class" + propName` prefixing for css embeds.
#[must_use]
pub fn class_embed_css_name(symbol: &str) -> String {
    class_embed_css_name_from_hashes(symbol, ASSETS_SWF_SOURCE_HASH)
}

/// Same as [`class_embed_css_name`] but over an explicit resolved-source
/// hash (lets callers pin or probe values other than the blessed one).
///
/// NOTE: the attribute sum only ever observes the resolved path through its
/// hash, so no path string is needed — the sum is rebuilt from `resolved_hash`
/// directly (`source`/`_resolvedSource` entries both hash to it).
#[must_use]
pub fn class_embed_css_name_from_hashes(symbol: &str, resolved_hash: i32) -> String {
    // Attribute map at hash time (AtEmbed.tokenizeAndResolveSource):
    // {source: R, symbol: S, original: "Assets.swf", _resolvedSource: R}.
    // Only H(R) = resolved_hash enters the sum.
    let mut hash: i32 = 0;
    hash = hash.wrapping_add(java_string_hash("source") ^ resolved_hash);
    hash = hash.wrapping_add(java_string_hash("symbol") ^ java_string_hash(symbol));
    hash = hash.wrapping_add(java_string_hash("original") ^ java_string_hash("Assets.swf"));
    hash = hash.wrapping_add(java_string_hash("_resolvedSource") ^ resolved_hash);
    let base = format!("_embed_css_Assets.swf_{resolved_hash}_{symbol}");
    format!("_class{}", create_mangled_name(&base, hash))
}

/// JDK8 `HashMap<String, V>` iteration order with an explicit
/// initial capacity (`new HashMap(initialCapacity)`); the table
/// starts at `tableSizeFor(initialCapacity)` on first insertion
/// and doubles past the 0.75 threshold after insertion. Verified
/// against Java FXG text-attribute orders (see `fxg::text` tests).
#[must_use]
pub fn hashmap_iteration_order_sized(keys: &[String], initial_capacity: usize) -> Vec<usize> {
    fn spread(h: i32) -> u32 {
        let h = h.cast_unsigned();
        h ^ (h >> 16)
    }
    fn table_size_for(cap: usize) -> usize {
        let mut n = cap - 1;
        n |= n >> 1;
        n |= n >> 2;
        n |= n >> 4;
        n |= n >> 8;
        n |= n >> 16;
        (n + 1).min(1 << 30)
    }
    let mut table: Vec<Vec<usize>> = Vec::new();
    let mut cap = 0usize;
    let mut threshold = 0usize;
    let mut len = 0usize;
    for (i, k) in keys.iter().enumerate() {
        if table.is_empty() {
            cap = table_size_for(initial_capacity.max(1));
            threshold = cap * 3 / 4;
            table = vec![Vec::new(); cap];
        }
        let h = spread(java_string_hash(k));
        table[(h as usize) & (cap - 1)].push(i);
        len += 1;
        if len > threshold {
            let new_cap = cap * 2;
            let mut new_table: Vec<Vec<usize>> = vec![Vec::new(); new_cap];
            for (idx, bucket) in table.iter().enumerate() {
                let (mut lo, mut hi) = (Vec::new(), Vec::new());
                for &entry in bucket {
                    let eh = spread(java_string_hash(&keys[entry]));
                    if (eh as usize) & cap == 0 {
                        lo.push(entry);
                    } else {
                        hi.push(entry);
                    }
                }
                new_table[idx].extend(lo);
                if idx + cap < new_cap {
                    new_table[idx + cap].extend(hi);
                }
            }
            table = new_table;
            cap = new_cap;
            threshold = cap * 3 / 4;
        }
    }
    let mut order = Vec::with_capacity(keys.len());
    for bucket in &table {
        order.extend(bucket.iter().copied());
    }
    order
}

/// JDK8 `HashMap<String, V>` iteration order for a fixed insertion sequence.
///
/// The SWF `ExportAssets` *definition* order is insertion order
/// (`Frame.exportDefs`, an `ArrayList`), but `SymbolClass` order follows the
/// `HashMap` bucket walk (`SymbolClass.class2tag`), which is what this
/// returns: indices into `keys` (insertion order) in iteration order.
///
/// Model: default table (capacity 16, load factor 0.75), hash spread
/// `h ^ (h >>> 16)`, bucket `(cap - 1) & spread`, tail insertion, doubling
/// resize past the threshold with order-preserving lo/hi split. Verified
/// against the blessed `SymbolClass` orders (see tests).
#[must_use]
pub fn hashmap_iteration_order(keys: &[String]) -> Vec<usize> {
    fn spread(h: i32) -> u32 {
        let h = h.cast_unsigned();
        h ^ (h >> 16)
    }
    let mut cap: usize = 16;
    let mut table: Vec<Vec<usize>> = vec![Vec::new(); cap];
    let mut len = 0usize;
    let mut threshold = cap * 3 / 4;
    for (i, k) in keys.iter().enumerate() {
        if len >= threshold {
            let new_cap = cap * 2;
            let mut new_table: Vec<Vec<usize>> = vec![Vec::new(); new_cap];
            for bucket in &table {
                // JDK8 TreeNode-free split: hash & oldCap decides lo/hi,
                // each side keeping bucket order.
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
        let h = spread(java_string_hash(k));
        table[(h as usize) & (cap - 1)].push(i);
        len += 1;
    }
    let mut order = Vec::with_capacity(keys.len());
    for bucket in &table {
        order.extend(bucket.iter().copied());
    }
    order
}

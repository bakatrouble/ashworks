#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "Java HashMap model: wrapping i32 sums and small-table float sizing; table indices stay far below u32::MAX"
)]
//! Java-compat string hashing for generated embed class names.
//!
//! Phase-out note (batch 2): the JDK8 `HashMap` bucket-order models
//! (`hashmap_iteration_order{,_sized}`) now return insertion order.
//! The string hash itself is retained because generated
//! `_class_embed_css_…` names are reconstructed across crates
//! (styles codegen, linker `SymbolClass` binding, AS3 embed
//! handling) and every producer/consumer must agree on the naming
//! scheme; see `class_embed_css_name`.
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
//! Resolved-source hash segment (ported rule):
//!
//! - `AtEmbed.createResolved` (`AtEmbed.java:208-215`): for the
//!   `"_embed_css_"` prefix, `sourceValue += "_" +
//!   values.get(Transcoder.RESOLVED_SOURCE).hashCode()` — the value is a
//!   `String`, so this is `java_string_hash` of the resolved name. The
//!   suffixed `sourceValue` is then the `path` argument of
//!   `createMangledName(Source, ...)` (`AtEmbed.java:353-388`), whose
//!   `source.resolve(path)` finds no such file, so its `f.hashCode()` xor
//!   (`AtEmbed.java:367-369`) contributes nothing.
//! - `AtEmbed.tokenizeAndResolveSource` (`AtEmbed.java:482-488`):
//!   `resolvedName = resolvedFile.getName().replace('\\', '/')`, stored
//!   under both `Transcoder.RESOLVED_SOURCE` (`"_resolvedSource"`,
//!   `Transcoder.java:64`) and `Transcoder.SOURCE` (`"source"`,
//!   `Transcoder.java:60`); `Transcoder.ORIGINAL` (`"original"`,
//!   `Transcoder.java:65`) holds the truncated pre-resolution source.
//!   Callers pass that `resolvedName` (this module applies the same
//!   `'\'` -> `'/'` normalisation to its argument).
//! - `VirtualFile.getName()` shapes callers produce:
//!   `LocalFile` (`LocalFile.java:54-63`) is
//!   `FileUtil.getCanonicalPath(f)` (`FileUtil.java:334-344`:
//!   `File.getCanonicalPath()`, falling back to absolute path);
//!   a SWC entry is `VirtualZipFile` (`VirtualZipFile.java:141-144`)
//!   named `<zip path>$<entry>` (`VirtualZipFile.java:187-188`,
//!   `SwcLazyReadArchive.java:74-75`, zip path via
//!   `ZipFileHolder.java:66-69`). Both implementations'
//!   `hashCode()` are `getName().hashCode()` (`LocalFile.java:184-187`,
//!   `VirtualZipFile.java:199-202`), but the segment above hashes the
//!   already-normalised name string stored in the attribute map.
//! - Reference value: at the bless flexlib
//!   `/home/user/Applications/apache-flex-sdk-4.16.1-bin`, the resolved
//!   name `/home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks/libs/framework.swc$Assets.swf`
//!   hashes to `298482229`, and the attribute hashes below then
//!   reproduce all five blessed `_class_embed_css_*` names byte-exact
//!   (see `blessed_css_names_match`). The segment itself is
//!   machine-path-derived in Java; the golden comparator masks it by
//!   pattern (`golden_harness::normalize::mask_assets_swf_source_hash`)
//!   and the trailing attribute hash likewise, so parity does not pin
//!   the digits — but the port now computes them from the caller's
//!   actual resolved source instead of a bless-machine constant.
//! - `Embed(source, symbol)` attribute maps at hash time are
//!   `{source: <resolved>, symbol: <symbol>, original: <source>,
//!   _resolvedSource: <resolved>}` (see `AtEmbed.tokenizeAndResolveSource`
//!   plus the `symbol` entry from `AtEmbed.java:147-159` / `:475`).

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

/// Full generated class name for a CSS
/// `Embed(source="<source>", symbol="<symbol>")` asset, e.g. for
/// `source = "Assets.swf"`, `symbol = "mx.skins.cursor.BusyCursor"` and
/// the bless-flexlib resolved source (module docs)
/// `_class_embed_css_Assets_swf_298482229_mx_skins_cursor_BusyCursor_827079503`.
///
/// `resolved_source` is the `resolvedName` of
/// `AtEmbed.tokenizeAndResolveSource` (`AtEmbed.java:484-488`):
/// `resolvedFile.getName()` with `'\'` -> `'/'` (applied here too, so a
/// raw `getName()` is also accepted). Mirrors
/// `AtEmbed.createResolved` with prefix `"_embed_css_"`
/// (`AtEmbed.java:208-218`, which appends
/// `"_" + resolvedSource.hashCode()` to the source value), then
/// `createMangledName` (`AtEmbed.java:353-398`), then
/// `EmbedEvaluator`'s `"_class" + propName` prefixing for css embeds
/// (`EmbedEvaluator.java:165-171`).
///
/// `source` is the truncated pre-resolution source (`original` entry),
/// exactly as written in the `Embed(...)` declaration.
#[must_use]
pub fn class_embed_css_name(source: &str, symbol: &str, resolved_source: &str) -> String {
    let resolved: String = resolved_source.replace('\\', "/");
    let resolved_hash = java_string_hash(&resolved);
    // Attribute map at hash time (AtEmbed.tokenizeAndResolveSource):
    // {source: R, symbol: S, original: <source>, _resolvedSource: R}.
    // Only H(R) enters the sum for the two R entries.
    let mut hash: i32 = 0;
    hash = hash.wrapping_add(java_string_hash("source") ^ resolved_hash);
    hash = hash.wrapping_add(java_string_hash("symbol") ^ java_string_hash(symbol));
    hash = hash.wrapping_add(java_string_hash("original") ^ java_string_hash(source));
    hash = hash.wrapping_add(java_string_hash("_resolvedSource") ^ resolved_hash);
    let base = format!("_embed_css_{source}_{resolved_hash}_{symbol}");
    format!("_class{}", create_mangled_name(&base, hash))
}

/// Insertion order for `keys`.
///
/// Phase-out: this used to emulate JDK8 `HashMap` bucket order for an
/// explicitly sized table. Callers now use insertion (first-seen)
/// order; the initial-capacity argument is retained only for API
/// compatibility with existing callers and no longer affects the
/// result.
#[must_use]
pub fn hashmap_iteration_order_sized(keys: &[String], _initial_capacity: usize) -> Vec<usize> {
    (0..keys.len()).collect()
}

/// Insertion order for `keys` (indices `0..keys.len()`).
///
/// Phase-out: this used to emulate the JDK8 `HashMap` bucket walk
/// (default capacity 16, load factor 0.75). The SWF `SymbolClass`
/// and asset orders derived from it are now insertion order, which
/// is deterministic and preserves declaration order; the function
/// name/signature are retained for existing callers outside this
/// batch (linker/compiler-core), which thereby also pick up
/// insertion order.
#[must_use]
pub fn hashmap_iteration_order(keys: &[String]) -> Vec<usize> {
    (0..keys.len()).collect()
}

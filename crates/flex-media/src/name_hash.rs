//! Deterministic string hashing for generated embed class names.
//!
//! Generated `_class_embed_css_…` names are reconstructed across
//! crates (styles codegen, linker `SymbolClass` binding, AS3
//! embed handling), so every producer/consumer must agree on the
//! naming scheme; see `class_embed_css_name`. The hash is FNV-1a
//! 32 over UTF-8 bytes (phase-out R4; previously the Java
//! `String.hashCode` 31-based form — generated names are
//! same-compile bindings and the comparator masks the hash
//! segments). `flex-css` carries an identical twin (`name_hash`
//! there); the pinned vectors in each crate's tests must agree.
//!
//! Resolved-source input formation (unchanged): callers pass the
//! resolved name with `'\'` → `'/'` applied (here too).
//! `LocalFile` shapes are canonical absolute paths; a SWC entry
//! is the `VirtualZipFile` name `<zip path>$<entry>`. The
//! attribute map at hash time is
//! `{source: <resolved>, symbol: <symbol>, original: <source>,
//! _resolvedSource: <resolved>}`.

/// FNV-1a 32-bit hash over the UTF-8 bytes of `s`.
#[must_use]
pub fn name_hash(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for byte in s.as_bytes() {
        h ^= u32::from(*byte);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// Wrapping sum of `name_hash(key) ^ name_hash(value)` over the
/// entries (Map-entry-hash shape over our own string hash).
#[must_use]
pub fn attrs_hash(entries: &[(&str, &str)]) -> u32 {
    let mut h: u32 = 0;
    for (k, v) in entries {
        h = h.wrapping_add(name_hash(k) ^ name_hash(v));
    }
    h
}

/// Scrubbed mangled name: `base` scrubbed to `[A-Za-z0-9_]` with
/// `'_' + hash` appended.
#[must_use]
pub fn create_mangled_name(base: &str, hash: u32) -> String {
    let scrubbed: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("{scrubbed}_{hash}")
}

/// Full generated class name for a CSS
/// `Embed(source="<source>", symbol="<symbol>")` asset, e.g. for
/// `source = "Assets.swf"`, `symbol = "mx.skins.cursor.BusyCursor"`
/// and a resolved source `R`:
/// `_class_embed_css_Assets_swf_<name_hash(R)>_mx_skins_cursor_BusyCursor_<attrs_hash>`.
///
/// `resolved_source` is the resolved name with `'\'` → `'/'`
/// (applied here too, so a raw name is also accepted). Mirrors
/// `AtEmbed.createResolved` with prefix `"_embed_css_"` (which
/// appends `"_" + resolvedSource` hash to the source value), then
/// `createMangledName`, then the `"_class" + propName` prefixing
/// for css embeds (`EmbedEvaluator.java:165-171`).
///
/// `source` is the truncated pre-resolution source (`original`
/// entry), exactly as written in the `Embed(...)` declaration.
#[must_use]
pub fn class_embed_css_name(source: &str, symbol: &str, resolved_source: &str) -> String {
    let resolved: String = resolved_source.replace('\\', "/");
    let resolved_hash = name_hash(&resolved);
    // Attribute map at hash time:
    // {source: R, symbol: S, original: <source>, _resolvedSource: R}.
    let mut hash: u32 = 0;
    hash = hash.wrapping_add(name_hash("source") ^ resolved_hash);
    hash = hash.wrapping_add(name_hash("symbol") ^ name_hash(symbol));
    hash = hash.wrapping_add(name_hash("original") ^ name_hash(source));
    hash = hash.wrapping_add(name_hash("_resolvedSource") ^ resolved_hash);
    let base = format!("_embed_css_{source}_{resolved_hash}_{symbol}");
    format!("_class{}", create_mangled_name(&base, hash))
}

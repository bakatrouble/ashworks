//! Deterministic string hashing for generated embed names.
//!
//! Shared naming scheme by which generated `_embed_css_…` names
//! are reconstructed across crates (`flex-css`, `flex-media`,
//! `flex-linker`, `flex-as3`): every producer and consumer of
//! those names must keep agreeing on it. The hash is FNV-1a 32
//! over the UTF-8 bytes (phase-out R4; previously the Java
//! `String.hashCode` 31-based form — generated names are
//! same-compile bindings, and the comparator masks the hash
//! segments, so the values are not a byte-parity requirement).
//! `flex-media` carries an identical twin (`name_hash` there);
//! the pinned vectors in each crate's tests must agree.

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
    let base = format!("_embed_css_{truncated}_{}", name_hash(resolved_source));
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
        name_hash(resolved_source)
    );
    Some(create_mangled_name(&base, hash))
}

//! Deterministic string hashing for generated embed names.
//!
//! Phase-out note (batch 2): the JDK8 `HashMap` bucket-order emulation
//! that used to live here is gone; callers emit first-seen (source)
//! order instead. The 31-based string hash below is retained: it is
//! the shared naming scheme by which generated `_embed_css_…` names
//! are reconstructed across crates (`flex-css`, `flex-media`,
//! `flex-linker`, `flex-as3`), so every producer and consumer of those
//! names must keep agreeing on it. It is a plain deterministic hash
//! over the name inputs, not a byte-parity requirement on its own.

/// `java.lang.String.hashCode()`: `s[0]*31^(n-1) + ... + s[n-1]` over
/// UTF-16 code units, wrapping `i32`. Retained as the shared
/// embed-naming hash (see module docs).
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

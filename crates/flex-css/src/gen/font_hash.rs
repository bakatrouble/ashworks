//! Java `HashMap.hashCode()` over a `@font-face` rule's embed-params
//! map (`FontFaceRule.initialize` + the `_file`/`_line` entries
//! `addFontFaceRule` adds), for `AtEmbed.createMangledName` prop names.

use crate::java_hash::java_string_hash;
use crate::model::{FontFaceRule, FontSource};

/// Java `HashMap.hashCode()` over the `FontFaceRule.initialize`
/// embed-params map (+`_file`/`_line` from `addFontFaceRule`): sum of
/// `key.hashCode() ^ value.hashCode()` per entry. A multi-source
/// `sourceList` hashes its elements' values (the Java `LocalSource`/
/// `URLSource` identity hashes are run-relative and masked).
pub(super) fn font_embed_params_hash(face: &FontFaceRule, path: &str) -> i32 {
    let mut entries: Vec<(String, i32)> = Vec::new();
    let mut put = |key: &str, value_hash: i32| {
        entries.push((key.to_string(), value_hash));
    };
    let mut mime = "application/x-font";
    if face.sources.len() == 1
        && let FontSource::Url(url) = &face.sources[0]
        && url.to_lowercase().ends_with(".swf")
    {
        mime = "application/x-shockwave-flash";
    }
    put("mimeType", java_string_hash(mime));
    if let Some(family) = face.family.as_deref() {
        put("fontName", java_string_hash(family));
        match face.sources.len() {
            0 => put("systemFont", java_string_hash(family)),
            1 => match &face.sources[0] {
                FontSource::Url(url) => put("source", java_string_hash(url)),
                FontSource::Local(name) => put("systemFont", java_string_hash(name)),
            },
            _ => {
                let mut list_hash: i32 = 1;
                for source in &face.sources {
                    let value = match source {
                        FontSource::Url(url) => url,
                        FontSource::Local(name) => name,
                    };
                    list_hash = list_hash
                        .wrapping_mul(31)
                        .wrapping_add(java_string_hash(value));
                }
                put("sourceList", list_hash);
            }
        }
    }
    // Java descriptor lookups by name precedence, values via
    // `Descriptor.getIdentAsString`: `getUnicodeRange`
    // (`FontFaceRule.java:390-412`, then trimmed and cut at `;`),
    // `getFlashType` (`:415-440`), `getCompactFontFormat` (`:442-455`).
    let extra_value = |names: &[&str]| {
        names.iter().find_map(|name| {
            face.extra
                .iter()
                .find(|decl| decl.name.eq_ignore_ascii_case(name))
                .map(|decl| crate::value::ident_as_string(&decl.value))
        })
    };
    if let Some(range) = extra_value(&["unicode-range", "unicodeRange"]) {
        let range = range.trim();
        let range = range.split(';').next().unwrap_or(range);
        put("unicodeRange", java_string_hash(range));
    }
    if let Some(flash_type) = extra_value(&[
        "advanced-anti-aliasing",
        "advancedAntiAliasing",
        "flash-type",
        "flashType",
    ]) {
        put("advancedAntiAliasing", java_string_hash(&flash_type));
    }
    if let Some(cff) = extra_value(&["embedAsCFF", "embed-as-cff"]) {
        put("embedAsCFF", java_string_hash(&cff));
    }
    if face.bold {
        put("fontWeight", java_string_hash("bold"));
    }
    if face.italic {
        put("fontStyle", java_string_hash("italic"));
    }
    put("_file", java_string_hash(path));
    if path.contains('\\') {
        put("_pathsep", java_string_hash("true"));
    }
    // Java `_line` is the opening-brace line + 1 (driver-captured
    // `hash_line`); programmatic rules fall back to the rule line.
    let hash_line = if face.hash_line != 0 {
        face.hash_line
    } else {
        face.line
    };
    put("_line", java_string_hash(&hash_line.to_string()));
    let mut hash: i32 = 0;
    for (key, value_hash) in entries {
        hash = hash.wrapping_add(java_string_hash(&key) ^ value_hash);
    }
    hash
}

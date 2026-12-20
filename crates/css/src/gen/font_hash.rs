//! Naming hash over a `@font-face` rule's embed-params map
//! (`FontFaceRule.initialize` + the `_file`/`_line` entries
//! `addFontFaceRule` adds), for mangled prop names: wrapping sum
//! of `name_hash(key) ^ name_hash(value)` per entry (entries
//! already reduced to value hashes below).

use crate::model::{FontFaceRule, FontSource};
use crate::name_hash::name_hash;

/// Naming hash over the `FontFaceRule.initialize` embed-params
/// map (+`_file`/`_line` from `addFontFaceRule`). A multi-source
/// `sourceList` folds its elements' value hashes in order.
pub(super) fn font_embed_params_hash(face: &FontFaceRule, path: &str) -> u32 {
    let mut entries: Vec<(String, u32)> = Vec::new();
    let mut put = |key: &str, value_hash: u32| {
        entries.push((key.to_string(), value_hash));
    };
    let mut mime = "application/x-font";
    if face.sources.len() == 1
        && let FontSource::Url(url) = &face.sources[0]
        && url.to_lowercase().ends_with(".swf")
    {
        mime = "application/x-shockwave-flash";
    }
    put("mimeType", name_hash(mime));
    if let Some(family) = face.family.as_deref() {
        put("fontName", name_hash(family));
        match face.sources.len() {
            0 => put("systemFont", name_hash(family)),
            1 => match &face.sources[0] {
                FontSource::Url(url) => put("source", name_hash(url)),
                FontSource::Local(name) => put("systemFont", name_hash(name)),
            },
            _ => {
                let mut list_hash: u32 = 1;
                for source in &face.sources {
                    let value = match source {
                        FontSource::Url(url) => url,
                        FontSource::Local(name) => name,
                    };
                    list_hash = list_hash.wrapping_mul(31).wrapping_add(name_hash(value));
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
        put("unicodeRange", name_hash(range));
    }
    if let Some(flash_type) = extra_value(&[
        "advanced-anti-aliasing",
        "advancedAntiAliasing",
        "flash-type",
        "flashType",
    ]) {
        put("advancedAntiAliasing", name_hash(&flash_type));
    }
    if let Some(cff) = extra_value(&["embedAsCFF", "embed-as-cff"]) {
        put("embedAsCFF", name_hash(&cff));
    }
    if face.bold {
        put("fontWeight", name_hash("bold"));
    }
    if face.italic {
        put("fontStyle", name_hash("italic"));
    }
    put("_file", name_hash(path));
    if path.contains('\\') {
        put("_pathsep", name_hash("true"));
    }
    // Java `_line` is the opening-brace line + 1 (driver-captured
    // `hash_line`); programmatic rules fall back to the rule line.
    let hash_line = if face.hash_line != 0 {
        face.hash_line
    } else {
        face.line
    };
    put("_line", name_hash(&hash_line.to_string()));
    let mut hash: u32 = 0;
    for (key, value_hash) in entries {
        hash = hash.wrapping_add(name_hash(&key) ^ value_hash);
    }
    hash
}

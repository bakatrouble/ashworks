//! Static-text font resolution outcome (`transcode_fresh`
//! split from `xfl_static_text` for the file-size cap):
//! ready / gate-document (named face).

use crate::xfl_static_text::{EmbeddedFont, StaticFontKey, resolve_font_bytes};
use std::collections::HashMap;

/// Outcome of resolving one static element's font keys:
/// ready to embed, or gate the document on the named face.
pub(crate) enum FreshFonts {
    /// Every uncached key resolved and transcoded.
    Ready(HashMap<StaticFontKey, ash_media::FontGlyphSet>),
    /// A face is unresolved, a glyph is missing, or
    /// transcoding failed (face named for the diagnostic).
    Gate(String),
}

/// Resolve + transcode every uncached font. Resolution
/// order per key: project-exported outlines for the face
/// (`project_fonts`, by stripped face / item name), then
/// system fonts by family. Any failure gates with the face
/// named (no silent drop or substitution).
pub(crate) fn transcode_fresh(
    keys: &[StaticFontKey],
    cache: &HashMap<StaticFontKey, EmbeddedFont>,
    project_fonts: &HashMap<String, Vec<u8>>,
) -> FreshFonts {
    let mut fresh = HashMap::new();
    for key in keys {
        if cache.contains_key(key) {
            continue;
        }
        let stripped = key.0.strip_suffix('*').unwrap_or(&key.0);
        let Some(bytes) = project_fonts
            .get(stripped)
            .cloned()
            .or_else(|| resolve_font_bytes(&key.0, key.1, key.2))
        else {
            return FreshFonts::Gate(key.0.clone());
        };
        let Ok(transcode) = ash_media::font::transcode_font(
            &bytes,
            &ash_media::font::FontOptions::default(),
            &key.3,
        ) else {
            return FreshFonts::Gate(key.0.clone());
        };
        if !transcode.set.missing.is_empty() {
            return FreshFonts::Gate(key.0.clone());
        }
        fresh.insert(key.clone(), transcode.set);
    }
    FreshFonts::Ready(fresh)
}

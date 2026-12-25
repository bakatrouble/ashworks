//! Static-text font resolution outcome (`transcode_fresh`
//! split from `xfl_static_text` for the file-size cap):
//! ready / gate-document (named face).

use crate::xfl_static_text::{StaticFontKey, resolve_font_bytes};
use std::collections::HashMap;

/// Outcome of resolving one static element's font keys:
/// ready to embed, or gate the document on the named face.
pub(crate) enum FreshFonts {
    /// Every uncached key resolved and transcoded.
    Ready(HashMap<StaticFontKey, ash_media::FontGlyphSet>),
    /// A face is unresolved, a glyph is missing, or
    /// transcoding failed (the full diagnostic text).
    Gate(String),
}

/// Resolve + transcode every given font key (callers
/// pass only the charsets still missing from the
/// shared fonts). Resolution order per key:
/// project-exported outlines for the face
/// (`project_fonts`, by stripped face / item name),
/// then system fonts by family. Any failure gates
/// with the face named (no silent drop or substitution).
pub(crate) fn transcode_fresh(
    keys: &[StaticFontKey],
    project_fonts: &HashMap<String, Vec<u8>>,
) -> FreshFonts {
    let mut fresh = HashMap::new();
    for key in keys {
        let stripped = key.0.strip_suffix('*').unwrap_or(&key.0);
        let project = project_fonts.get(stripped).cloned();
        let source = if project.is_some() {
            "project font file"
        } else {
            "system font"
        };
        let Some(bytes) = project.or_else(|| resolve_font_bytes(&key.0, key.1, key.2)) else {
            return FreshFonts::Gate(format!(
                "unresolved font family '{}' for static text (no project font file or system font)",
                key.0
            ));
        };
        let Ok(transcode) = ash_media::font::transcode_font(
            &bytes,
            &ash_media::font::FontOptions::default(),
            &key.3,
        ) else {
            return FreshFonts::Gate(format!(
                "font '{}' for static text: the {source} could not be transcoded",
                key.0
            ));
        };
        if !transcode.set.missing.is_empty() {
            let missing: String = transcode.set.missing.iter().take(12).collect();
            return FreshFonts::Gate(format!(
                "font '{}' for static text: the {source} lacks glyphs {missing:?} used by the text",
                key.0
            ));
        }
        fresh.insert(key.clone(), transcode.set);
    }
    FreshFonts::Ready(fresh)
}

//! Static-text font resolution outcome (`transcode_fresh`
//! split from `xfl_static_text` for the file-size cap):
//! ready / drop-element / gate-document.

use crate::xfl_static_text::{EmbeddedFont, StaticFontKey, resolve_font_bytes};
use std::collections::HashMap;

/// Outcome of resolving one static element's font keys:
/// ready to embed, drop the element, or gate the document.
pub(crate) enum FreshFonts {
    /// Every uncached key resolved and transcoded.
    Ready(HashMap<StaticFontKey, flex_media::FontGlyphSet>),
    /// A document library face could not be embedded (see
    /// `static_text_char`): the element drops, the document
    /// lowers.
    Drop,
    /// A non-library face is unresolved, a glyph is missing
    /// from a non-library face, or transcoding failed.
    Gate,
}

/// Whether `face` names a document library font (FFDec `*`
/// import marker stripped, as in dynamic resolution). The
/// set carries both library item names and `font` family
/// names: FFDec emits items named e.g. `Fonts/Font 39` whose
/// family (`raw_attrs["font"]`, `Raleway Thin`) is what text
/// runs carry as their face.
pub(crate) fn is_library_face(
    face: &str,
    library_faces: &std::collections::HashSet<String>,
) -> bool {
    library_faces.contains(face.strip_suffix('*').unwrap_or(face))
}

/// Resolve + transcode every uncached font. An unresolved
/// face or missing glyph in a *library* face drops the whole
/// element (`FreshFonts::Drop`); the same failure in any
/// other face gates (`FreshFonts::Gate`).
pub(crate) fn transcode_fresh(
    keys: &[StaticFontKey],
    cache: &HashMap<StaticFontKey, EmbeddedFont>,
    library_faces: &std::collections::HashSet<String>,
) -> FreshFonts {
    let mut fresh = HashMap::new();
    for key in keys {
        if cache.contains_key(key) {
            continue;
        }
        let library = is_library_face(&key.0, library_faces);
        let Some(bytes) = resolve_font_bytes(&key.0, key.1, key.2) else {
            return if library {
                FreshFonts::Drop
            } else {
                FreshFonts::Gate
            };
        };
        let Ok(transcode) = flex_media::font::transcode_font(
            &bytes,
            &flex_media::font::FontOptions::default(),
            &key.3,
        ) else {
            return FreshFonts::Gate;
        };
        if !transcode.set.missing.is_empty() {
            return if library {
                FreshFonts::Drop
            } else {
                FreshFonts::Gate
            };
        }
        fresh.insert(key.clone(), transcode.set);
    }
    FreshFonts::Ready(fresh)
}

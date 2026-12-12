//! Font embed spike: `TTF` → `DefineFont2`/`DefineFont3` glyph extraction.
//!
//! Mirrors the Batik-manager half of `FontTranscoder` → `CachedFontManager` →
//! `FontBuilder`: resolve a face, walk a charset, collect one outline +
//! advance per character, then pack `Font.codeTable / glyphShapeTable /
//! advanceTable / boundsTable` with layout metrics and an empty kerning
//! table. Emits Ruffle `swf::Font` (tag 48/75) so the bytes can be
//! write→read round-tripped.
//!
//! `DefineFont4` (CFF) is intentionally out of scope: the Java SDK never
//! builds it (decode + clone only), so there is no builder to mirror —
//! see the spike doc for the coverage report.
mod model;
mod select;
mod shapes;
mod text;

pub use model::{
    FontGlyphSet, GlyphOutline, SWF_EM_SQUARE, Segment, extract_ttf, extract_ttf_index,
    ttc_face_count,
};
pub use select::{full_face_charset, range_charset};
pub use shapes::{advance_tag_units, flatten_cubic, glyph_shape_records, to_swf_font};
pub use text::{
    FontLicense, FontOptions, FontTranscode, SystemFontHit, ab_glyph_advance, cff_table_bytes,
    classify_fs_type, face_copyright, face_fs_type, find_system_font, find_system_font_bytes,
    find_system_font_in, flatten_cubic_adaptive, parse_unicode_ranges, transcode_font,
};

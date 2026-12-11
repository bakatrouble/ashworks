//! `flex-media`: fonts, images, audio, SVG/FXG transcoders
//! (`media/*Transcoder`, `FXGCompiler`, `FlexFXG2SWFTranscoder`;
//! `fxgutils` merged per plan §2).
//!
//! Spike: MIME dispatch registry + documented transcoder order.
//! No real raster/parse work yet — each kind maps to its planned Rust
//! crate (per `docs/plan-mxmlc-rs.md` §1.2) and returns a stub tag hint
//! the linker can emit.

/// Crate identifier, mirroring the Java package family it ports.
pub const CRATE_NAME: &str = "flex-media";

pub mod embed_check;
pub mod font;
pub mod fxg;
pub mod java_hash;
pub mod mp3;
pub mod pbj;
pub mod svg;
pub mod swf_symbol;
pub mod transcoder;
pub mod zlib;

pub use embed_check::{check_embed, EmbedDiag, EmbedMeta};
pub use font::{
    ab_glyph_advance, advance_tag_units, cff_table_bytes, charset_from_ranges, classify_fs_type,
    extract_ttf, extract_ttf_index, face_fs_type, flatten_cubic, flatten_cubic_adaptive,
    full_face_charset, glyph_shape_records, parse_unicode_ranges, to_swf_font, transcode_font,
    ttc_face_count, FontGlyphSet, FontLicense, FontOptions, FontTranscode, GlyphOutline, Segment,
    SWF_EM_SQUARE,
};
pub use fxg::{
    fxg_to_swf, fxg_to_swf_with_images, parse_fxg_color, transcode_fxg, validate_fxg, FxgBitmap,
    FxgError, FxgFill, FxgGate, FxgGroup, FxgMapping, FxgPiece, FxgPlacement, FxgShape, FxgSprite,
    FxgStroke, FxgSwf, FxgSwfSprite, FxgTarget, FxgValidation, FxgWarning,
};
pub use image::{
    bitmap_fill_shape, transcode_jpeg, transcode_jpeg3, transcode_lossless_compressed,
    transcode_png, ImageError, Jpeg3Asset, JpegAsset, LosslessAsset, Scale9Grid,
};
pub use java_hash::{
    attrs_hash, class_embed_css_name, class_embed_css_name_from_hashes, create_mangled_name,
    hashmap_iteration_order, java_abs, java_string_hash, ASSETS_SWF_SOURCE_HASH,
};
pub use mp3::{define_sound_data, make_sound, probe_mp3, sound_format, Mp3Error, Mp3SoundInfo};
pub use pbj::{transcode_pbj, PbjError, PBJ_MAGIC};
pub use svg::{
    svg_to_swf, svg_to_swf_with_fonts, transcode_svg, transcode_svg_with_fonts,
    transcode_svg_with_system_fonts, FillMap, Gate, MappedShape, NodeMapping, StrokeMap,
    SvgPlacement, SvgRaster, SvgSprite, SvgSwfSprite, MAX_SWF_GRADIENT_RECORDS,
    SVG_FLATTEN_TOLERANCE_PX,
};
pub use swf_symbol::{extract_symbol_tags, ExtractedSymbol, SymbolSource};
pub use transcoder::{TranscoderKind, TRANSCODER_ORDER};
pub use zlib::{zlib_compress, zlib_compress_best};

/// Placeholder entry point for future media transcoding.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}

/// Image transcoders: JPEG → `DefineBitsJpeg2`, PNG → `DefineBitsLossless`.
pub mod image;

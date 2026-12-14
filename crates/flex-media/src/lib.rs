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
pub use swf_symbol::java_place_matrix;
pub mod transcoder;
pub mod xfl;
pub(crate) mod xfl_bitmap;
pub mod xfl_button;
pub(crate) mod xfl_gradient;
pub(crate) mod xfl_mask;
pub(crate) mod xfl_merge;
pub mod xfl_place;
pub mod xfl_registration;
pub(crate) mod xfl_scripts;
pub mod xfl_sprite;
pub mod xfl_text;
pub mod zlib;

pub use embed_check::{
    EmbedDiag, EmbedMeta, EmbedResolveContext, FONT_FACE_BOLD, FONT_FACE_ITALIC, FONT_FACE_PLAIN,
    check_embed, check_embed_with_context, font_face_is_bold, font_face_is_italic, font_face_style,
    is_bold, is_bold_font_face_rule, is_italic, is_italic_font_face_rule,
};
pub use font::{
    FontGlyphSet, FontLicense, FontOptions, FontTranscode, GlyphOutline, SWF_EM_SQUARE, Segment,
    SystemFontHit, ab_glyph_advance, advance_tag_units, cff_table_bytes, classify_fs_type,
    extract_ttf, extract_ttf_index, face_copyright, face_fs_type, find_system_font, flatten_cubic,
    flatten_cubic_adaptive, full_face_charset, glyph_shape_records, parse_unicode_ranges,
    range_charset, to_swf_font, transcode_font, ttc_face_count,
};
pub use fxg::{
    FlexResourceResolver, FxgBitmap, FxgError, FxgFill, FxgGate, FxgGroup, FxgMapping, FxgPiece,
    FxgPlacement, FxgShape, FxgSprite, FxgStroke, FxgSwf, FxgSwfSprite, FxgSymbolClass, FxgTarget,
    FxgTextWrapper, FxgValidation, FxgWarning, fxg_text_wrappers, fxg_text_wrappers_with_seed,
    fxg_to_swf, fxg_to_swf_with_class, fxg_to_swf_with_images, parse_fxg_color, transcode_fxg,
    transcode_fxg_symbol_class, validate_fxg,
};
pub use image::{
    ImageError, Jpeg3Asset, JpegAsset, LosslessAsset, Scale9Grid, bitmap_fill_shape,
    transcode_jpeg, transcode_jpeg3, transcode_lossless_compressed, transcode_png,
};
pub use java_hash::{
    ASSETS_SWF_SOURCE_HASH, attrs_hash, class_embed_css_name, class_embed_css_name_from_hashes,
    create_mangled_name, hashmap_iteration_order, hashmap_iteration_order_sized, java_abs,
    java_string_hash,
};
pub use mp3::{Mp3Error, Mp3SoundInfo, define_sound_data, make_sound, probe_mp3, sound_format};
pub use pbj::{PBJ_MAGIC, PbjError, transcode_pbj};
pub use svg::{
    FillMap, Gate, MAX_SWF_GRADIENT_RECORDS, MappedShape, NodeMapping, SVG_FLATTEN_TOLERANCE_PX,
    StrokeMap, SvgPlacement, SvgRaster, SvgSprite, SvgSwfSprite, svg_to_swf, svg_to_swf_with_fonts,
    transcode_svg, transcode_svg_with_fonts, transcode_svg_with_system_fonts,
};
pub use swf_symbol::{ExtractedSymbol, SymbolSource, extract_symbol_tags};
pub use transcoder::{
    DispatchOutcome, EmbedContext, EmbedRequest, EmbedTranscodeError, RoutedEmbed, SKIN_MIME,
    TRANSCODER_ORDER, TranscodedAsset, TranscoderKind, mime_for_source, route_embed,
    transcode_embed,
};
pub use xfl::{lower_shape, shape_payload};
pub use xfl_bitmap::{
    lower_document, lower_document_with_generator, lower_document_with_package,
    lower_document_with_package_and_generator,
};
pub use xfl_registration::{
    DocumentRegistration, RegistrationGate, RegistrationRecord, RegistrationReport,
    SymbolRegistration, defined_sprite_ids, lower_document_with_package_and_generator_report,
    registration_records, registration_report, remap_registration_records,
};
pub use xfl_scripts::{
    FrameScript, TimelineClasses, TimelineGenerator, TimelineIdentity, TimelineRequest,
    TimelineSlot, document_frame_scripts,
};
pub use xfl_sprite::{FileResolver, Lowerer};
pub use zlib::{zlib_compress, zlib_compress_best};

/// Placeholder entry point for future media transcoding.
#[must_use]
pub fn stub() -> &'static str {
    CRATE_NAME
}

/// Image transcoders: JPEG → `DefineBitsJpeg2`, PNG → `DefineBitsLossless`.
pub mod image;

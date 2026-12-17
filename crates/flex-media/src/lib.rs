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
pub mod mp3;
pub mod name_hash;
pub mod pbj;
pub mod svg;
pub mod swf_symbol;
pub mod transcoder;
pub mod xfl;
pub(crate) mod xfl_bitmap;
pub(crate) mod xfl_bitmap_choice;
pub(crate) mod xfl_blend;
pub mod xfl_button;
pub(crate) mod xfl_decompose;
pub(crate) mod xfl_filters;
pub(crate) mod xfl_gradient;
pub(crate) mod xfl_hints;
pub(crate) mod xfl_leaves;
pub(crate) mod xfl_leftover;
pub(crate) mod xfl_mask;
pub(crate) mod xfl_measure;
pub(crate) mod xfl_merge;
pub(crate) mod xfl_morph;
pub(crate) mod xfl_paint;
pub mod xfl_place;
pub(crate) mod xfl_publish;
pub(crate) mod xfl_scale_grid;
pub use xfl_publish::{
    PublishHeaderOptions, publish_as3_strict, publish_header_options, publish_omit_trace,
};
pub(crate) mod xfl_filter_curves;
pub(crate) mod xfl_filter_support;
pub(crate) mod xfl_font_embed;
#[path = "xfl_font_ranges.generated.rs"]
pub(crate) mod xfl_font_ranges;
pub(crate) mod xfl_graphic;
pub(crate) mod xfl_motion_object;
pub mod xfl_registration;
pub(crate) mod xfl_scripts;
pub(crate) mod xfl_sound;
pub mod xfl_sprite;
pub(crate) mod xfl_static_layout;
pub(crate) mod xfl_static_runs;
pub(crate) mod xfl_static_text;
pub(crate) mod xfl_stream;
pub(crate) mod xfl_stream_loop;
pub(crate) mod xfl_stream_mp3;
pub(crate) mod xfl_symbol_sprite;
pub mod xfl_text;
pub(crate) mod xfl_text_html;
pub(crate) mod xfl_timemap;
pub(crate) mod xfl_tween;
pub mod zlib;

pub use embed_check::{
    EmbedDiag, EmbedMeta, EmbedResolveContext, FONT_FACE_BOLD, FONT_FACE_ITALIC, FONT_FACE_PLAIN,
    check_embed, check_embed_with_context, font_face_is_bold, font_face_is_italic, font_face_style,
    is_bold, is_bold_font_face_rule, is_italic, is_italic_font_face_rule, path_root_for,
    resolve_embed,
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
    FxgPlacement, FxgScalingGrid, FxgShape, FxgSprite, FxgStroke, FxgSwf, FxgSwfSprite,
    FxgSymbolClass, FxgTarget, FxgTextWrapper, FxgValidation, FxgWarning, fxg_text_wrappers,
    fxg_to_swf, fxg_to_swf_with_class, fxg_to_swf_with_images, parse_fxg_color, transcode_fxg,
    transcode_fxg_symbol_class, validate_fxg,
};
pub use image::{
    ImageError, Jpeg3Asset, JpegAsset, LosslessAsset, Scale9Grid, bitmap_fill_shape,
    transcode_jpeg, transcode_jpeg3, transcode_lossless_compressed, transcode_png,
};
pub use mp3::{Mp3Error, Mp3SoundInfo, define_sound_data, make_sound, probe_mp3, sound_format};
pub use name_hash::{attrs_hash, class_embed_css_name, create_mangled_name, name_hash};
pub use pbj::{PBJ_MAGIC, PbjError, transcode_pbj};
pub use svg::{
    FillMap, FontDatabase, Gate, MAX_SWF_GRADIENT_RECORDS, MappedShape, NodeMapping,
    SVG_FLATTEN_TOLERANCE_PX, StrokeMap, SvgPlacement, SvgRaster, SvgSprite, SvgSwfSprite,
    load_system_font_database, svg_to_swf, svg_to_swf_with_fonts, svg_to_swf_with_fonts_db,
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

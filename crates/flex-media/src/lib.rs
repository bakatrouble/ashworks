//! `flex-media`: fonts, images, audio, SVG/FXG transcoders
//! (`media/*Transcoder`, `FXGCompiler`, `FlexFXG2SWFTranscoder`;
//! `fxgutils` merged per plan §2).
//!
//! Each kind is a real transcoder: [`font`] parses TTF/TTC faces and
//! emits SWF font tags, [`image`] (used through the re-exports below)
//! converts JPEG/PNG to `DefineBits*` tags, [`mp3`] probes and emits
//! sound tags, [`svg`] rasterizes SVG to SWF shapes/bitmaps, [`fxg`]
//! compiles FXG documents to SWF, and [`pbj`] wraps Pixel Bender
//! kernels. [`transcoder`] is the MIME dispatch registry
//! ([`TRANSCODER_ORDER`] documents the Java order) that routes an
//! embed request to the matching transcoder and returns the tags for
//! the linker to emit; [`embed_check`] validates `Embed` metadata
//! (font faces, source resolution) before dispatch. XFL timeline
//! compilation is not media transcoding and lives in `flex-xfl-compile`.

pub mod embed_check;
pub mod font;
pub mod fxg;
pub mod mp3;
pub mod name_hash;
pub mod pbj;
pub mod svg;
pub mod swf_symbol;
pub mod transcoder;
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
pub use zlib::{zlib_compress, zlib_compress_best};

/// Image transcoders: JPEG → `DefineBitsJpeg2`, PNG → `DefineBitsLossless`.
pub mod image;

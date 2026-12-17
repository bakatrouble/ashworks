//! SVG → SWF-shape prototype (spike; transcoder only, no linker changes).
//!
//! Replaces the Java path `SVGTranscoder` → Batik `SpriteTranscoder` → GVT
//! paint on `SpriteGraphics2D` → `TagList` → `DefineSprite(framecount = 1)`.
//!
//! Parse layer only: `usvg` 0.51 builds the `Tree` (normalizes paths,
//! resolves `use`/refs, flattens text when fonts are available); no
//! `resvg`/`tiny-skia` rasterization is used. Each node is classified as
//! either mapping cleanly onto an SWF shape construct (`DefineShape3` +
//! `PlaceObject2` per `SpriteGraphics2D.defineShape`, `DefineBitsLossless2` /
//! `DefineBitsJPEG2` for images) or needing gating (no SWF equivalent, or
//! Java itself dropped it silently).
//!
//! Java behavior notes mirrored here:
//! - gzip input is accepted (`SVGTranscoder.isGZIPCompressed` magic sniff;
//!   `usvg` handles SVGZ itself via its default `svgz` feature).
//! - The Batik pipeline is static: `DefineSprite.framecount = 1`, scripts off
//!   (`KEY_EXECUTE_ONLOAD = false`), viewport 400×400 fallback, 96 dpi.
//! - Text is vectorized, never a font: `SpriteGraphics2D.drawString` calls
//!   `drawStringAsShape`. The `usvg` analogue is `Text::flattened` paths.
//! - `scale9Grid` args are applied after transcoding
//!   (`MovieTranscoder.defineScalingGrid`); unrelated to shape conversion.
mod api;
mod classify;
mod emit;
mod gradient;
mod nested;
mod paint;
mod raster;
mod raster_collect;
mod refs;
mod refscan;
mod shape;

pub(crate) use api::maybe_decompress;
pub use api::{
    FillMap, FontDatabase, Gate, MAX_SWF_GRADIENT_RECORDS, MappedShape, NodeMapping,
    SVG_FLATTEN_TOLERANCE_PX, SegmentCounts, StrokeMap, SvgSprite, load_system_font_database,
    svg_to_swf_with_fonts, svg_to_swf_with_fonts_db, transcode_svg, transcode_svg_with_fonts,
    transcode_svg_with_system_fonts,
};
pub use emit::{SvgPlacement, SvgRaster, SvgSwfSprite, svg_to_swf};
pub(crate) use refs::IMG_DOCUMENT_NULL;
pub(crate) use refscan::{RefKind, defined_ids, mask_definition_nonempty, svg_refs};

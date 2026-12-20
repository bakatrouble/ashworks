#![expect(
    clippy::cast_possible_truncation,
    reason = "sprite canvas size in twips; document sizes are canvas-bounded so the i32 cast cannot overflow"
)]
use super::classify::walk_group;
use super::emit::{EmitCx, SvgSwfSprite, emit_group};
use super::refs::{check_transcode_refs, strip_empty_mask_refs};
use std::borrow::Cow;
use std::io::Read as _;
use usvg::Tree;

/// Parse SVG with caller-supplied fonts so `<text>` resolves to vector
/// outlines (the analogue of `SpriteGraphics2D.drawStringAsShape`).
///
/// `fonts` are raw TTF/OTF bytes loaded into a `fontdb` database behind
/// `usvg::FontdbResolver`; without this the default `NoFonts` resolver
/// drops text subtrees in preprocessing (see [`transcode_svg`]).
/// Hermetic: no system fonts (see [`transcode_svg_with_system_fonts`]).
pub fn transcode_svg_with_fonts(bytes: &[u8], fonts: &[Vec<u8>]) -> Result<SvgSprite, String> {
    let xml = maybe_decompress(bytes)?;
    let tree = svg_tree_with_fonts(&xml, fonts, false, None)?;
    let size = tree.size();
    let mut sprite = SvgSprite {
        width: size.width(),
        height: size.height(),
        ..SvgSprite::default()
    };
    walk_group(tree.root(), &mut sprite);
    gate_dropped_text(&xml, &tree, &mut sprite);
    Ok(sprite)
}

/// Parse SVG with caller-supplied fonts plus the system font database.
///
/// Hermetic-first: embedded faces win (UA family defaults to the first
/// embedded face, as in [`transcode_svg_with_fonts`]); system fonts only
/// fill gaps the embedded set cannot cover. Mirrors the Batik full-stack
/// path where AWT fell back to installed fonts.
pub fn transcode_svg_with_system_fonts(
    bytes: &[u8],
    fonts: &[Vec<u8>],
) -> Result<SvgSprite, String> {
    let xml = maybe_decompress(bytes)?;
    let tree = svg_tree_with_fonts(&xml, fonts, true, None)?;
    let size = tree.size();
    let mut sprite = SvgSprite {
        width: size.width(),
        height: size.height(),
        ..SvgSprite::default()
    };
    walk_group(tree.root(), &mut sprite);
    gate_dropped_text(&xml, &tree, &mut sprite);
    Ok(sprite)
}

/// Lower one SVG document to SWF shapes with caller-supplied fonts and an
/// optional system-font fallback (see [`transcode_svg_with_system_fonts`]).
pub fn svg_to_swf_with_fonts(
    bytes: &[u8],
    shape_id_base: u16,
    raster_id_base: u16,
    fonts: &[Vec<u8>],
    system_fonts: bool,
) -> Result<SvgSwfSprite, String> {
    let xml = maybe_decompress(bytes)?;
    let tree = svg_tree_with_fonts(&xml, fonts, system_fonts, None)?;
    check_transcode_refs(&xml, &tree)?;
    let mut out = SvgSwfSprite {
        width_twips: (tree.size().width() * 20.0).round() as i32,
        height_twips: (tree.size().height() * 20.0).round() as i32,
        ..SvgSwfSprite::default()
    };
    let mut cx = EmitCx {
        shape_id: shape_id_base,
        depth: 1,
        raster_base: raster_id_base,
    };
    emit_group(tree.root(), 1.0, &mut cx, &mut out);
    // Same explicit gate as the classify path: usvg preprocessing
    // drops text subtrees no supplied font resolves, and Java never
    // drops text (`drawStringAsShape` vectorizes it,
    // `AbstractGraphics2D.java:117-126`).
    if has_text_elements(&xml) && !tree.has_text_nodes() {
        out.gates.push(Gate {
            id: String::new(),
            element: "text",
            reason: "text elements dropped by usvg preprocessing: no supplied \
             font resolves this text; wire fontdb/system-fonts, then \
             vectorize via flattened paths like drawStringAsShape",
        });
    }
    Ok(out)
}

/// A loaded system font database ([`load_system_font_database`]), so
/// batch callers (the linker's parallel SVG prepare, slice 23) load
/// the system fonts once and share the clone across assets instead
/// of rescanning every installed face per asset. Cloning is the
/// `fontdb` Arc-shared handle clone.
pub type FontDatabase = usvg::fontdb::Database;

/// Load the host system font database once (see [`FontDatabase`]).
#[must_use]
pub fn load_system_font_database() -> FontDatabase {
    let mut db = usvg::fontdb::Database::new();
    db.load_system_fonts();
    db
}

/// [`svg_to_swf_with_fonts`] over a preloaded system database
/// (`db` is cloned per call; embedded `fonts` load on top of the
/// clone exactly as the per-call loader does).
pub fn svg_to_swf_with_fonts_db(
    bytes: &[u8],
    shape_id_base: u16,
    raster_id_base: u16,
    fonts: &[Vec<u8>],
    db: &FontDatabase,
) -> Result<SvgSwfSprite, String> {
    let xml = maybe_decompress(bytes)?;
    let tree = svg_tree_with_fonts(&xml, fonts, false, Some(db))?;
    check_transcode_refs(&xml, &tree)?;
    let mut out = SvgSwfSprite {
        width_twips: (tree.size().width() * 20.0).round() as i32,
        height_twips: (tree.size().height() * 20.0).round() as i32,
        ..SvgSwfSprite::default()
    };
    let mut cx = EmitCx {
        shape_id: shape_id_base,
        depth: 1,
        raster_base: raster_id_base,
    };
    emit_group(tree.root(), 1.0, &mut cx, &mut out);
    if has_text_elements(&xml) && !tree.has_text_nodes() {
        out.gates.push(Gate {
            id: String::new(),
            element: "text",
            reason: "text elements dropped by usvg preprocessing: no supplied \
             font resolves this text; wire fontdb/system-fonts, then \
             vectorize via flattened paths like drawStringAsShape",
        });
    }
    Ok(out)
}

fn svg_tree_with_fonts(
    xml: &[u8],
    fonts: &[Vec<u8>],
    system_fonts: bool,
    shared_db: Option<&FontDatabase>,
) -> Result<Tree, String> {
    let mut db = if let Some(db) = shared_db {
        db.clone()
    } else {
        let mut db = usvg::fontdb::Database::new();
        if system_fonts {
            db.load_system_fonts();
        }
        db
    };
    for f in fonts {
        db.load_font_data(f.clone());
    }
    // Batik's UA default font family is "Arial"
    // (`SpriteTranscoder.java:467`), used for bare `<text>` with no
    // font-family. usvg defaults to "Times New Roman", which renders
    // different glyph outlines, so mirror the Java UA default. An embedded
    // face still wins (the per-Embed font path).
    let mut options = usvg::Options::default();
    let family = if fonts.is_empty() {
        "Arial".to_string()
    } else {
        db.faces()
            .next()
            .and_then(|face| face.families.first().map(|f| f.0.clone()))
            .unwrap_or_else(|| "Arial".to_string())
    };
    options.font_family = family;
    let resolver = usvg::FontdbResolver::new(move || db);
    let resolvers = usvg::Resolvers {
        font: &resolver,
        ..usvg::Resolvers::default()
    };
    // Nested SVG documents inline pre-parse (the viewBox fit rule
    // is not recoverable from usvg's Image node); empty-mask
    // stripping then sees the merged document like Batik's paint.
    let resources_dir = options.resources_dir.clone().unwrap_or_default();
    let inlined = super::nested::inline_nested_svgs(xml, &resources_dir);
    let stripped = strip_empty_mask_refs(&inlined);
    Tree::from_data(&stripped, &options, &resolvers).map_err(|e| e.to_string())
}

/// Largest gradient stop list a SWF fill carries (Flash authoring limit;
/// extras are dropped, first-come).
pub const MAX_SWF_GRADIENT_RECORDS: usize = 8;

/// Cubic flatten tolerance for SVG→SWF lowering, in SVG user units (px).
/// SWF `DefineShape` has no cubic record, so every `CubicTo` becomes a
/// polyline run (Batik fed AWT cubics through a path the SWF side never
/// had — see `ShapeWithStyleBuilder`).
pub const SVG_FLATTEN_TOLERANCE_PX: f32 = 0.25;

/// How one SVG node maps onto SWF shape constructs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeMapping {
    /// Emits `DefineShape3` + `PlaceObject2` (fill and/or stroke).
    Shape,
    /// Emits `DefineBitsLossless2`/`DefineBitsJPEG2` + image shape
    /// (mirrors `SpriteGraphics2D.drawImage` / `drawJPEG`).
    Image,
    /// Vectorized via `usvg` flattened paths (≈ `drawStringAsShape`).
    /// Only clean when fonts resolve; otherwise gated.
    Text,
    /// Structural group that carries no paint itself; children decide.
    Passthrough,
    /// Cannot be represented; see `Gate::reason`.
    Gated,
}

/// Why a node cannot be transcoded directly.
#[derive(Debug, Clone)]
pub struct Gate {
    /// SVG element id (`usvg::Node::id`), may be empty.
    pub id: String,
    /// What kind of SVG construct hit the gate.
    pub element: &'static str,
    /// Why it is gated, with the Java/SWF rationale.
    pub reason: &'static str,
}

/// Per-segment counts of a `usvg` path (absolute coordinates).
///
/// SWF `DefineShape` records only cover move/line/quadratic curves
/// (`StyleChangeRecord`/`StraightEdgeRecord`/`CurvedEdgeRecord`):
/// `cubics > 0` means a flatten/degree-reduction pass is required
/// (Batik fed AWT cubics through `ShapeWithStyleBuilder`; SWF has no
/// cubic record).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentCounts {
    pub moves: u32,
    pub lines: u32,
    pub quads: u32,
    pub cubics: u32,
    pub closes: u32,
}

/// Fill classification for one path.
#[derive(Debug, Clone, PartialEq)]
pub enum FillMap {
    Solid {
        r: u8,
        g: u8,
        b: u8,
        opacity: f32,
    },
    LinearGradient {
        stops: usize,
        opacity: f32,
    },
    RadialGradient {
        stops: usize,
        opacity: f32,
    },
    /// Pattern paint: Java emits the shape with no fill style
    /// (`FillStyleBuilder.java:60-181` has no `PatternPaint` branch).
    Pattern,
}

/// Stroke classification for one path.
///
/// SWF `LineStyle` has no dash array and no gradient-on-stroke nuance
/// beyond flat/gradient fill bits; Batik's `ShapeWithStyleBuilder` likewise
/// has no dash handling, so dashed strokes were silently solid in Java.
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeMap {
    pub width_px: f32,
    pub dashed: bool,
    pub gradient: bool,
}

/// One mappable shape in the sprite.
#[derive(Debug, Clone)]
pub struct MappedShape {
    pub id: String,
    pub mapping: NodeMapping,
    pub segments: SegmentCounts,
    pub fill: Option<FillMap>,
    pub stroke: Option<StrokeMap>,
    /// Extra caveat, e.g. cubic flattening or even-odd winding.
    pub note: Option<&'static str>,
}

/// Prototype sprite: canvas size plus classified shapes and gates.
#[derive(Debug, Clone, Default)]
pub struct SvgSprite {
    pub width: f32,
    pub height: f32,
    pub shapes: Vec<MappedShape>,
    pub gates: Vec<Gate>,
}

/// Transcode SVG bytes to a classified prototype sprite.
///
/// Accepts plain SVG and gzip-compressed SVGZ: the gzip magic sniff
/// (`1f 8b` + deflate method, same as `SVGTranscoder.isGZIPCompressed`)
/// is mirrored here so text-presence scanning works on the decompressed
/// XML before `usvg` parsing. No rasterization, no SWF bytes —
/// callers map `shapes` onto `DefineShape3` emission later.
pub fn transcode_svg(bytes: &[u8]) -> Result<SvgSprite, String> {
    let xml = maybe_decompress(bytes)?;
    let inlined = super::nested::inline_nested_svgs(&xml, std::path::Path::new(""));
    let stripped = strip_empty_mask_refs(&inlined);
    let tree = Tree::from_data(
        &stripped,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .map_err(|e| e.to_string())?;
    let size = tree.size();
    let mut sprite = SvgSprite {
        width: size.width(),
        height: size.height(),
        ..SvgSprite::default()
    };
    walk_group(tree.root(), &mut sprite);
    gate_dropped_text(&xml, &tree, &mut sprite);
    Ok(sprite)
}

/// `usvg` preprocessing drops text subtrees outright when no font
/// resolver covers them (default `Resolvers` use `NoFonts`) — the walk
/// never sees them, so detect the loss from the source XML and gate
/// it explicitly instead of emitting an empty sprite. Java's Batik
/// path vectorizes every `<text>` (`drawStringAsShape`,
/// `AbstractGraphics2D.java:117-126`), so a dropped subtree is a gate,
/// never silent.
fn gate_dropped_text(xml: &[u8], tree: &Tree, sprite: &mut SvgSprite) {
    if has_text_elements(xml) && !tree.has_text_nodes() {
        gate(
            sprite,
            "",
            "text",
            "text elements dropped by usvg preprocessing: no font \
             resolution covers this text; wire fontdb/system-fonts, \
             then vectorize via flattened paths like drawStringAsShape",
        );
    }
}

/// Gzip sniff mirroring `SVGTranscoder.isGZIPCompressed`: magic `1f 8b`
/// plus deflate method byte. Returns decompressed XML for SVGZ input.
pub(crate) fn maybe_decompress(bytes: &[u8]) -> Result<Cow<'_, [u8]>, String> {
    if bytes.len() > 2 && bytes[0] == 0x1f && bytes[1] == 0x8b && bytes[2] == 8 {
        let mut dec = flate2::read::GzDecoder::new(bytes);
        let mut out = Vec::new();
        dec.read_to_end(&mut out).map_err(|e| e.to_string())?;
        Ok(Cow::Owned(out))
    } else {
        Ok(Cow::Borrowed(bytes))
    }
}

/// Cheap source-level check for text elements (`text`, `tspan`, `tref`,
/// `altGlyph`, `textPath`). Runs on decompressed XML.
pub(crate) fn has_text_elements(xml: &[u8]) -> bool {
    const MARKERS: &[&[u8]] = &[b"<text", b"<tspan", b"<tref", b"<altglyph", b"<textpath"];
    let lower = xml.to_ascii_lowercase();
    MARKERS
        .iter()
        .any(|m| lower.windows(m.len()).any(|w| w == *m))
}

pub(crate) fn gate(sprite: &mut SvgSprite, id: &str, element: &'static str, reason: &'static str) {
    sprite.gates.push(Gate {
        id: id.to_string(),
        element,
        reason,
    });
}

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "SWF color/matrix fields from clamped ratios and user-space units; canvas-bounded so the u8/i32 casts cannot overflow"
)]
use super::api::{Gate, MAX_SWF_GRADIENT_RECORDS, has_text_elements, maybe_decompress};
use super::refs::check_transcode_refs;
use super::shape::emit_node;
use usvg::{Group, Tree};

/// One raster payload referenced by an emitted sprite, in walk order.
#[derive(Debug, Clone)]
pub struct SvgRaster {
    /// Raw image bytes (verbatim `DefineBitsJpeg2` / decoded-then-lossless
    /// payload source, mirroring `drawJPEG` / `drawImage`).
    pub bytes: Vec<u8>,
    /// True for JPEG (verbatim passthrough); PNG/GIF go lossless.
    pub is_jpeg: bool,
    pub width: u16,
    pub height: u16,
    /// `DefineBitsLossless2` payload for the lossless path (empty when
    /// JPEG): premultiplied ARGB rows zlib-wrapped at level 9, matching
    /// the Java tag encoder's `markComp()` compression.
    pub data: Vec<u8>,
}

/// Placement of one shape inside the sprite (`PlaceObject` fields).
#[derive(Debug, Clone)]
pub struct SvgPlacement {
    pub shape_id: u16,
    pub depth: u16,
    pub matrix: swf::Matrix,
    /// Group opacity product (< 1.0 → `PlaceObject` CXForm alpha).
    pub alpha: Option<f32>,
    /// Clip layer: this placement clips depths `(depth+1)..=clip_depth`.
    /// SVG emission never sets it (Java ignores vector clips); retained
    /// for the linker placement passthrough.
    pub clip_depth: Option<u16>,
}

/// Owned SWF-side sprite build: `DefineShape` bodies plus placements and
/// raster payloads. The caller assigns character ids (linker asset path),
/// emits `DefineBits*` for [`SvgSwfSprite::rasters`], then wraps shapes +
/// `PlaceObject`s in `DefineSprite(framecount = 1)`.
#[derive(Debug, Clone, Default)]
pub struct SvgSwfSprite {
    pub width_twips: i32,
    pub height_twips: i32,
    pub shapes: Vec<swf::Shape>,
    pub placements: Vec<SvgPlacement>,
    pub rasters: Vec<SvgRaster>,
    pub gates: Vec<Gate>,
}

/// Lower one SVG document to SWF shapes.
///
/// `shape_id_base` numbers the emitted shapes; raster `i` (see
/// [`SvgSwfSprite::rasters`]) takes character id `raster_id_base + i`.
/// Static pipeline like Batik: `DefineSprite.framecount = 1`, no scripts.
pub fn svg_to_swf(
    bytes: &[u8],
    shape_id_base: u16,
    raster_id_base: u16,
) -> Result<SvgSwfSprite, String> {
    let xml = maybe_decompress(bytes)?;
    let stripped = super::refs::strip_empty_mask_refs(&xml);
    let tree = Tree::from_data(
        &stripped,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .map_err(|e| e.to_string())?;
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
            reason: "text elements dropped by usvg preprocessing: no font \
             resolution with default Resolvers (NoFonts); use \
             transcode_svg_with_fonts, then vectorize via flattened paths \
             like drawStringAsShape",
        });
    }
    Ok(out)
}

pub(crate) struct EmitCx {
    pub(crate) shape_id: u16,
    pub(crate) depth: u16,
    pub(crate) raster_base: u16,
}

/// Flatten a cubic Bézier (SVG user units) to a polyline via adaptive
/// subdivision. Endpoints inclusive of `p3`, exclusive of `p0`.
pub(crate) fn flatten_cubic_px(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    tolerance: f32,
    out: &mut Vec<(f32, f32)>,
    depth: u8,
) {
    let dx = p3.0 - p0.0;
    let dy = p3.1 - p0.1;
    let len_sq = dx * dx + dy * dy;
    let dist = |px: f32, py: f32| {
        if len_sq == 0.0 {
            ((px - p0.0).powi(2) + (py - p0.1).powi(2)).sqrt()
        } else {
            (dy * px - dx * py + p3.0 * p0.1 - p3.1 * p0.0).abs() / len_sq.sqrt()
        }
    };
    if depth >= 10 || (dist(p1.0, p1.1) <= tolerance && dist(p2.0, p2.1) <= tolerance) {
        out.push(p3);
        return;
    }
    let mid = |a: (f32, f32), b: (f32, f32)| (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1));
    let first = [mid(p0, p1), mid(p1, p2), mid(p2, p3)];
    let second = [mid(first[0], first[1]), mid(first[1], first[2])];
    let center = mid(second[0], second[1]);
    flatten_cubic_px(p0, first[0], second[0], center, tolerance, out, depth + 1);
    flatten_cubic_px(center, second[1], first[2], p3, tolerance, out, depth + 1);
}

pub(crate) fn usvg_to_swf_matrix(t: usvg::Transform) -> swf::Matrix {
    // Java's Batik placements always carry scale+translate fields
    // (`MatrixBuilder` sets `hasScale`; `nTranslateBits` floors at 1);
    // the SWF writer used here encodes identity scale and zero
    // translate the same way, so values pass through exact.
    // Components convert with `Math.rint` (round-half-even), like
    // Java `MatrixBuilder` — not truncation.
    let fixed = |v: f32| swf::Fixed16::from_bits((f64::from(v) * 65536.0).round_ties_even() as i32);
    swf::Matrix {
        a: fixed(t.sx),
        b: fixed(t.ky),
        c: fixed(t.kx),
        d: fixed(t.sy),
        tx: swf::Twips::new((f64::from(t.tx) * 20.0).round_ties_even() as i32),
        ty: swf::Twips::new((f64::from(t.ty) * 20.0).round_ties_even() as i32),
    }
}

pub(crate) fn swf_color(r: u8, g: u8, b: u8, opacity: f32) -> swf::Color {
    swf::Color {
        r,
        g,
        b,
        a: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
    }
}

pub(crate) fn swf_gradient(stops: &[usvg::Stop], opacity: f32) -> swf::Gradient {
    let records = stops
        .iter()
        .take(MAX_SWF_GRADIENT_RECORDS)
        .map(|s| {
            let c = s.color();
            swf::GradientRecord {
                ratio: (s.offset().get().clamp(0.0, 1.0) * 255.0).round() as u8,
                color: swf_color(c.red, c.green, c.blue, s.opacity().get() * opacity),
            }
        })
        .collect();
    // Gradient-space matrix is the gradient's own transform scaled to
    // twips; objectBoundingBox was already resolved to user units by usvg.
    swf::Gradient {
        matrix: swf::Matrix {
            a: swf::Fixed16::from_f32(20.0),
            b: swf::Fixed16::ZERO,
            c: swf::Fixed16::ZERO,
            d: swf::Fixed16::from_f32(20.0),
            tx: swf::Twips::ZERO,
            ty: swf::Twips::ZERO,
        },
        spread: swf::GradientSpread::Pad,
        interpolation: swf::GradientInterpolation::Rgb,
        records,
    }
}

pub(crate) fn emit_group(group: &Group, opacity: f32, cx: &mut EmitCx, out: &mut SvgSwfSprite) {
    // Cloned-graphics depth semantics (probe-verified): Batik paints
    // opacity and clipPath groups on a cloned `SpriteGraphics2D`
    // (`create()`), whose depth counter restarts at 1 because the clone
    // constructor (`SpriteGraphics2D.java:95-100`) does not copy
    // `depth`; the main counter is untouched by clone-drawn
    // placements. Plain groups share the main counter.
    let cloned = group.opacity().get() < 1.0 || group.clip_path().is_some();
    let saved_depth = cx.depth;
    if cloned {
        cx.depth = 1;
    }
    // Java parity (Batik `GraphicContext` offscreen path): a group
    // with its own `opacity < 1` rasterizes to a bitmap-fill shape
    // and the group alpha is dropped (no placement CXForm). Only
    // the contained solid-fill slice in `super::raster` qualifies;
    // everything else keeps the vector lowering below. A clipPath on
    // the group applies inside the offscreen raster (the clip is set
    // on the buffered-image graphics, `GraphicContext.java:308-324`),
    // but vector shapes ignore it: `defineShape`
    // (`SpriteGraphics2D.java:145-191`) never consults the clip.
    if group.opacity().get() < 1.0 && emit_opacity_raster(group, cx, out) {
        if cloned {
            cx.depth = saved_depth;
        }
        return;
    }
    let child_opacity = opacity * group.opacity().get();
    // Masks never reach here: a non-empty mask fails the transcode
    // before emission (see `super::api`), matching Java's exit-2
    // `Invalid image layout`. An empty mask is ignored by both.
    for node in group.children() {
        emit_node(node, child_opacity, cx, out);
    }
    if cloned {
        cx.depth = saved_depth;
    }
}

/// Rasterize an opacity group to a bitmap-fill shape (Java
/// `GraphicContext` offscreen parity). Returns false (no emission)
/// when the subtree is outside the contained slice.
fn emit_opacity_raster(group: &Group, cx: &mut EmitCx, out: &mut SvgSwfSprite) -> bool {
    let Some(rasterized) = super::raster::rasterize_opacity_group(group) else {
        return false;
    };
    let data = crate::zlib::zlib_compress_best(&rasterized.argb);
    let raster_id = cx.raster_base + out.rasters.len() as u16;
    out.rasters.push(SvgRaster {
        bytes: Vec::new(),
        is_jpeg: false,
        width: rasterized.width,
        height: rasterized.height,
        data,
    });
    let shape = crate::image::bitmap_fill_shape(
        cx.shape_id,
        raster_id,
        u32::from(rasterized.width),
        u32::from(rasterized.height),
        true,
        3,
    );
    out.shapes.push(shape);
    out.placements.push(SvgPlacement {
        shape_id: cx.shape_id,
        depth: cx.depth,
        matrix: swf::Matrix {
            a: swf::Fixed16::from_f32(1.0),
            d: swf::Fixed16::from_f32(1.0),
            tx: swf::Twips::new(rasterized.origin_x * 20),
            ty: swf::Twips::new(rasterized.origin_y * 20),
            ..swf::Matrix::default()
        },
        alpha: None,
        clip_depth: None,
    });
    cx.shape_id += 1;
    cx.depth += 1;
    true
}

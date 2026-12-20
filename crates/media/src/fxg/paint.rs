#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "SWF paint lowering: alpha ratios clamped to 0..1, weights canvas-bounded; the u8/i32 casts cannot overflow"
)]
use super::classify::{parse_f32, parse_fxg_color};
use super::gradient::{
    TwipBounds, bitmap_fill_matrix, focal_ratio, interpolation_mode, linear_gradient_matrix,
    radial_gradient_matrix, spread_mode,
};
use super::tree::FxgNode;

// ---------------------------------------------------------------------------
// Paint: FXG fill/stroke nodes → SWF fills
// ---------------------------------------------------------------------------

pub(crate) struct SwfPaint {
    pub(crate) fill: Option<swf::FillStyle>,
    pub(crate) line_styles: Vec<swf::LineStyle>,
}

/// Paint of one leaf. `bitmap` is the raster slot of the leaf's
/// `BitmapFill` (the emitter defined the image), when it has one.
/// Gradient matrices follow Java: fills use the edge bounds, strokes
/// the stroke-expanded shape bounds.
pub(crate) fn paint_for(
    node: &FxgNode,
    bitmap: Option<(u16, u32, u32)>,
    edge_bounds: &TwipBounds,
    shape_bounds: &TwipBounds,
    v1: bool,
) -> Result<SwfPaint, String> {
    let mut fill = None;
    let mut line_styles = Vec::new();
    for child in &node.children {
        match child.name.as_str() {
            "fill" => {
                for paint in &child.children {
                    fill = fill_node(paint, bitmap, edge_bounds, v1)?;
                    if fill.is_some() {
                        break;
                    }
                }
            }
            "stroke" => {
                for paint in &child.children {
                    if let Some(style) = stroke_node(paint, shape_bounds) {
                        line_styles.push(style);
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(SwfPaint { fill, line_styles })
}

fn gradient_stops(node: &FxgNode) -> Vec<swf::GradientRecord> {
    const MAX: usize = 8;
    node.children
        .iter()
        .filter(|c| c.name == "GradientEntry")
        .take(MAX)
        .map(|e| {
            let (r, g, b) =
                parse_fxg_color(e.attr("color").unwrap_or("#000000")).unwrap_or((0, 0, 0));
            swf::GradientRecord {
                ratio: (parse_f32(e.attr("ratio"), 0.0).clamp(0.0, 1.0) * 255.0).round() as u8,
                color: swf::Color {
                    r,
                    g,
                    b,
                    a: (parse_f32(e.attr("alpha"), 1.0).clamp(0.0, 1.0) * 255.0).round() as u8,
                },
            }
        })
        .collect()
}

fn gradient_fill(node: &FxgNode, bounds: &TwipBounds, radial: bool) -> swf::FillStyle {
    let gradient = swf::Gradient {
        matrix: if radial {
            radial_gradient_matrix(node, bounds)
        } else {
            linear_gradient_matrix(node, bounds)
        },
        spread: spread_mode(node),
        interpolation: interpolation_mode(node),
        records: gradient_stops(node),
    };
    if radial {
        // Java always emits the focal-radial fill type, even at ratio 0.
        swf::FillStyle::FocalGradient {
            gradient,
            focal_point: swf::Fixed8::from_f32(focal_ratio(node)),
        }
    } else {
        swf::FillStyle::LinearGradient(gradient)
    }
}

/// Java `ImageHelper.createShapeForImage` fill for a `BitmapImage`
/// element: 20x matrix, except v2 scale mode scales by
/// `rint(nodeSize·20·65536 / imgPx)` per axis.
pub(crate) fn bitmap_image_fill(
    node: &FxgNode,
    slot: u16,
    img_w: u32,
    img_h: u32,
    v1: bool,
) -> swf::FillStyle {
    let opt = |k: &str| node.attr(k).and_then(|v| v.parse::<f64>().ok());
    let (repeating, scaled) = if v1 {
        (node.attr("repeat") != Some("false"), false)
    } else {
        match node.attr("fillMode") {
            Some("repeat") => (true, false),
            Some("clip") => (false, false),
            _ => (false, true),
        }
    };
    let raw = |size_px: f64, img_px: u32| {
        (size_px * 20.0 * 65536.0 / f64::from(img_px.max(1))).round_ties_even() as i32
    };
    let matrix = if scaled {
        swf::Matrix {
            a: swf::Fixed16::from_bits(raw(opt("width").unwrap_or(f64::from(img_w)), img_w)),
            d: swf::Fixed16::from_bits(raw(opt("height").unwrap_or(f64::from(img_h)), img_h)),
            ..swf::Matrix::default()
        }
    } else {
        swf::Matrix {
            a: swf::Fixed16::from_f32(20.0),
            d: swf::Fixed16::from_f32(20.0),
            ..swf::Matrix::default()
        }
    };
    bitmap_fill(slot, repeating, matrix)
}

/// Java `ImageHelper.isBitmapFillWithClip` (`ImageHelper.java:197-228`):
/// a non-repeating `BitmapFill` takes the clip-sprite path, except a
/// v2 scale fill with no transform attributes at all (no
/// scaleX/scaleY/x/y, rotation absent or below `EPSILON`, no `Matrix`
/// child), which fills flat. Repeat detection mirrors
/// `bitmapFillModeIsRepeat` (`ImageHelper.java:178-188`; the v1
/// `repeat` attribute defaults true, `BitmapFillNode.java:49`, and
/// v2 `fillMode` defaults to scale, `:68`).
pub(crate) fn bitmap_fill_needs_clip(node: &FxgNode, v1: bool) -> bool {
    // Effective fillMode: a v1 document ignores the attribute at
    // parse (`BitmapFillNode.java:156-157`), staying at the SCALE
    // default, so repeat comes only from the v1 `repeat` attribute.
    let repeating = (v1 && node.attr("repeat") != Some("false"))
        || (!v1 && node.attr("fillMode") == Some("repeat"));
    if repeating {
        return false;
    }
    let fill_mode = node.attr("fillMode").unwrap_or("scale");
    if !v1 && fill_mode == "scale" {
        let opt = |k: &str| node.attr(k).and_then(|v| v.parse::<f64>().ok());
        let plain_rotation = opt("rotation").is_none_or(|r| r.abs() < 0.00001);
        let untransformed = opt("scaleX").is_none()
            && opt("scaleY").is_none()
            && opt("x").is_none()
            && opt("y").is_none()
            && plain_rotation
            && !node.children.iter().any(|c| c.name == "Matrix");
        return !untransformed;
    }
    true
}

/// Java `ImageHelper.bitmapImageNeedsClipping` for a
/// `BitmapImage`/`BitmapGraphic` element (`ImageHelper.java:159-170`):
/// clip mode (v2 `fillMode="clip"`, or v1 `repeat="false"` — the v1
/// parse ignores `fillMode`, `BitmapGraphicNode.java:106-109`) with
/// the element rect larger than the image on some axis. Unset
/// width/height compare false (NaN), so they never clip.
pub(crate) fn bitmap_image_needs_clipping(
    node: &FxgNode,
    img_w: u32,
    img_h: u32,
    v1: bool,
) -> bool {
    let clip_mode = (v1 && node.attr("repeat") == Some("false"))
        || (!v1 && node.attr("fillMode") == Some("clip"));
    if !clip_mode {
        return false;
    }
    let exceeds = |attr: &str, img: u32| {
        node.attr(attr)
            .and_then(|v| v.parse::<f64>().ok())
            .is_some_and(|n| f64::from(img) < n)
    };
    exceeds("width", img_w) || exceeds("height", img_h)
}

/// Java clip-rect dimension for a bitmap element
/// (`FXG2SWFTranscoder.bitmapWithClip`, `:215-216`):
/// `(image < node) ? image : node`, with an unset node dimension
/// (NaN in Java) collapsing to 0.
pub(crate) fn image_clip_dim(img_px: u32, node: &FxgNode, attr: &str) -> f64 {
    match node.attr(attr).and_then(|v| v.parse::<f64>().ok()) {
        Some(n) if f64::from(img_px) < n => f64::from(img_px),
        Some(n) => n,
        None => 0.0,
    }
}

/// Java invisible-bitmap-rect dimension (the `!visible` arm,
/// `FXG2SWFTranscoder.java:303-304` when clipping,
/// `:294-295` otherwise): unset node size falls back to the image.
pub(crate) fn image_invisible_dim(img_px: u32, node: &FxgNode, attr: &str, clipped: bool) -> f64 {
    match node.attr(attr).and_then(|v| v.parse::<f64>().ok()) {
        Some(n) if clipped && f64::from(img_px) < n => f64::from(img_px),
        Some(n) => n,
        None => f64::from(img_px),
    }
}

/// The image element's display dimension: the node attribute, or
/// the image size when unset (`ImageHelper.createShapeForImage`,
/// `:89-93`).
pub(crate) fn image_display_dim(img_px: u32, node: &FxgNode, attr: &str) -> f64 {
    node.attr(attr)
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(f64::from(img_px))
}

/// Bitmap fill of a defined image slot; `matrix` is the Java
/// fill matrix (`bitmapFillMatrix` / `createShapeForImage`).
pub(crate) fn bitmap_fill(slot: u16, repeating: bool, matrix: swf::Matrix) -> swf::FillStyle {
    swf::FillStyle::Bitmap {
        id: slot,
        matrix,
        is_smoothed: true,
        is_repeating: repeating,
    }
}

fn fill_node(
    node: &FxgNode,
    bitmap: Option<(u16, u32, u32)>,
    bounds: &TwipBounds,
    v1: bool,
) -> Result<Option<swf::FillStyle>, String> {
    match node.name.as_str() {
        "SolidColor" => {
            let (r, g, b) =
                parse_fxg_color(node.attr("color").unwrap_or("#000000")).unwrap_or((0, 0, 0));
            let a = (parse_f32(node.attr("alpha"), 1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
            Ok(Some(swf::FillStyle::Color(swf::Color { r, g, b, a })))
        }
        "LinearGradient" => Ok(Some(gradient_fill(node, bounds, false))),
        "RadialGradient" => Ok(Some(gradient_fill(node, bounds, true))),
        // The slot is the image index the linker remaps to a character
        // id; the matrix is Java's `bitmapFillMatrix` over this fill.
        "BitmapFill" => match bitmap {
            Some((slot, img_w, img_h)) => {
                // `bitmapFillModeIsRepeat` (`ImageHelper.java:178-188`)
                // over the effective (v1-ignored) fillMode.
                let repeating = (v1 && node.attr("repeat") != Some("false"))
                    || (!v1 && node.attr("fillMode") == Some("repeat"));
                Ok(Some(bitmap_fill(
                    slot,
                    repeating,
                    bitmap_fill_matrix(node, img_w, img_h, bounds, v1),
                )))
            }
            None => Err("BitmapFill needs the embed pipeline (source= + mime)".to_string()),
        },
        _ => Ok(None),
    }
}

/// Java `createGenericLineStyle` flags from stroke attributes
/// (defaults: round caps/joints, normal scale mode, no pixel hinting).
fn generic_line_style(node: &FxgNode) -> swf::LineStyle {
    let weight = parse_f32(node.attr("weight"), 1.0);
    let width = (f64::from(weight) * 20.0).round_ties_even() as i32;
    let cap = match node.attr("caps") {
        Some("none") => swf::LineCapStyle::None,
        Some("square") => swf::LineCapStyle::Square,
        _ => swf::LineCapStyle::Round,
    };
    let join = match node.attr("joints") {
        Some("bevel") => swf::LineJoinStyle::Bevel,
        Some("miter") => swf::LineJoinStyle::Miter(swf::Fixed8::from_f32(parse_f32(
            node.attr("miterLimit"),
            3.0,
        ))),
        _ => swf::LineJoinStyle::Round,
    };
    let mut style = swf::LineStyle::new()
        .with_width(swf::Twips::new(width))
        .with_start_cap(cap)
        .with_end_cap(cap)
        .with_join_style(join)
        .with_is_pixel_hinted(node.attr("pixelHinting") == Some("true"));
    // NB: the fork's NO_H_SCALE/NO_V_SCALE bits are swapped vs SWF
    // (Java: noHScale<<1, noVerticalScale<<2), so the setters are
    // deliberately crossed here to land on Java's bytes.
    match node.attr("scaleMode") {
        Some("vertical") => style = style.with_allow_scale_y(false),
        Some("horizontal") => style = style.with_allow_scale_x(false),
        Some("none") => {
            style = style.with_allow_scale_x(false).with_allow_scale_y(false);
        }
        _ => {}
    }
    style
}

fn stroke_node(node: &FxgNode, bounds: &TwipBounds) -> Option<swf::LineStyle> {
    match node.name.as_str() {
        "SolidColorStroke" => {
            let (r, g, b) =
                parse_fxg_color(node.attr("color").unwrap_or("#000000")).unwrap_or((0, 0, 0));
            let a = (parse_f32(node.attr("alpha"), 1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
            Some(
                generic_line_style(node).with_fill_style(swf::FillStyle::Color(swf::Color {
                    r,
                    g,
                    b,
                    a,
                })),
            )
        }
        "LinearGradientStroke" => {
            Some(generic_line_style(node).with_fill_style(gradient_fill(node, bounds, false)))
        }
        "RadialGradientStroke" => {
            Some(generic_line_style(node).with_fill_style(gradient_fill(node, bounds, true)))
        }
        _ => None,
    }
}

#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF shape fields: guarded u16 dims, ratios clamped to 0..1, twips canvas-bounded; the casts cannot overflow"
)]
use super::emit::{swf_color, swf_gradient};
use super::gradient::{linear_matrix, radial_matrix};
use usvg::Paint;

/// Java `FillStyleBuilder.build(paint, bounds, transform)`
/// (`FillStyleBuilder.java:60-181`):
/// - `Color` → solid fill;
/// - linear/radial paints → gradient fill with the Java matrix;
/// - `PatternPaint` has no branch → no fill style (see pattern lane).
///
/// `width`/`height` are the *shape geometry* bounds in px — Java
/// passes `shape.getBounds2D()` (`ShapeWithStyleBuilder.java:48-49`)
/// into `FillStyleBuilder.build`.
pub(super) fn swf_fill_from_paint(
    paint: &Paint,
    opacity: f32,
    width: f32,
    height: f32,
) -> Option<swf::FillStyle> {
    match paint {
        Paint::Color(c) => Some(swf::FillStyle::Color(swf_color(
            c.red, c.green, c.blue, opacity,
        ))),
        Paint::LinearGradient(g) => Some(swf::FillStyle::LinearGradient(swf_gradient(
            g.stops(),
            opacity,
            linear_matrix(g, width, height),
        ))),
        Paint::RadialGradient(g) => {
            // Flash has no focal point: Java always emits a radial
            // gradient (`FillStyleBuilder.java:132-159`, focal code
            // commented out at :136-138) regardless of fx/fy.
            Some(swf::FillStyle::RadialGradient(swf_gradient(
                g.stops(),
                opacity,
                radial_matrix(g, width, height),
            )))
        }
        Paint::Pattern(_) => None,
    }
}

/// SWF `LineStyle` for a `usvg` stroke, mirroring Java
/// `LineStyleBuilder.build` (`LineStyleBuilder.java:41-52`): a color is
/// set only when the paint is a `Color`, so gradients and patterns both
/// ride a fully transparent line style at the stroke width (the
/// `BasicStroke` width rounded with `Math.rint`). Dashed strokes fall
/// back to solid (Java parity: the SWF `LineStyle` has no dash array).
pub(super) fn line_style_for(stroke: &usvg::Stroke, width: f32, height: f32) -> swf::LineStyle {
    let fill = match stroke.paint() {
        Paint::Color(c) => {
            swf::FillStyle::Color(swf_color(c.red, c.green, c.blue, stroke.opacity().get()))
        }
        // Gradient strokes are authored paint: keep them visible as
        // a LineStyle2 fill (DefineShape4). Java drops non-Color
        // strokes, which makes the stroke invisible — a defect.
        Paint::LinearGradient(_) | Paint::RadialGradient(_) => {
            swf_fill_from_paint(stroke.paint(), stroke.opacity().get(), width, height).unwrap_or(
                swf::FillStyle::Color(swf::Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                }),
            )
        }
        // Pattern tiling has no SWF stroke representation; keep the
        // Java-compatible transparent fallback.
        Paint::Pattern(_) => swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        }),
    };
    swf::LineStyle::new()
        .with_width(swf::Twips::new((stroke.width().get() * 20.0).round() as i32))
        .with_fill_style(fill)
}

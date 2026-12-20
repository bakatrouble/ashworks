#![expect(
    clippy::cast_possible_truncation,
    reason = "SWF shape fields: guarded u16 dims, ratios clamped to 0..1, twips canvas-bounded; the casts cannot overflow"
)]
use super::emit::{swf_color, swf_gradient};
use super::gradient::{linear_matrix, radial_geometry, swf_interpolation, swf_spread};
use usvg::Paint;

/// Map an SVG paint to an SWF fill style with SVG semantics:
/// - `Color` → solid;
/// - linear → gradient matrix from the transformed endpoints; a
///   degenerate vector becomes the SVG-specified solid last stop;
/// - radial → radial or focal gradient from center/radius/focus;
/// - pattern → no fill style (Java `PatternPaint` fallthrough).
pub(super) fn swf_fill_from_paint(paint: &Paint, opacity: f32) -> Option<swf::FillStyle> {
    match paint {
        Paint::Color(c) => Some(swf::FillStyle::Color(swf_color(
            c.red, c.green, c.blue, opacity,
        ))),
        Paint::LinearGradient(g) => {
            let matrix = linear_matrix(g);
            if matrix.a.get() == 0 && matrix.b.get() == 0 {
                // Only when the SWF fixed16 matrix cannot express any
                // extent (both gradient-axis bits round to zero) does
                // SVG's zero-length rule apply: solid last stop. A
                // small but representable span (0.5 px -> 20 bits)
                // stays a gradient.
                let stop = g.stops().last()?;
                let c = stop.color();
                return Some(swf::FillStyle::Color(swf_color(
                    c.red,
                    c.green,
                    c.blue,
                    stop.opacity().get() * opacity,
                )));
            }
            Some(swf::FillStyle::LinearGradient(swf_gradient(
                g.stops(),
                opacity,
                matrix,
                swf_spread(g.spread_method()),
                swf_interpolation(g.color_interpolation()),
            )))
        }
        Paint::RadialGradient(g) => {
            let geo = radial_geometry(g);
            let gradient = swf_gradient(
                g.stops(),
                opacity,
                geo.matrix,
                swf_spread(g.spread_method()),
                swf_interpolation(g.color_interpolation()),
            );
            Some(match geo.focal_point {
                Some(focal) => swf::FillStyle::FocalGradient {
                    gradient,
                    focal_point: swf::Fixed8::from_f32(focal),
                },
                None => swf::FillStyle::RadialGradient(gradient),
            })
        }
        Paint::Pattern(_) => None,
    }
}

/// SWF `LineStyle` for a `usvg` stroke. Gradient strokes stay visible
/// as a complex line style (DefineShape4); pattern strokes have no
/// tiling representation and fall back to transparent.
pub(super) fn line_style_for(stroke: &usvg::Stroke) -> swf::LineStyle {
    let fill = match stroke.paint() {
        Paint::Color(c) => {
            swf::FillStyle::Color(swf_color(c.red, c.green, c.blue, stroke.opacity().get()))
        }
        Paint::LinearGradient(_) | Paint::RadialGradient(_) => {
            swf_fill_from_paint(stroke.paint(), stroke.opacity().get()).unwrap_or(
                swf::FillStyle::Color(swf::Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 0,
                }),
            )
        }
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

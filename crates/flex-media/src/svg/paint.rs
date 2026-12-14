#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF shape fields: guarded u16 dims, ratios clamped to 0..1, twips canvas-bounded; the casts cannot overflow"
)]
use super::emit::{swf_color, swf_gradient};
use usvg::Paint;

/// Shared paint mapping: `usvg` fill paint → SWF `FillStyle` (`None` for
/// pattern paint: Batik's `PatternPaint` matches no branch in
/// `FillStyleBuilder.build` (`FillStyleBuilder.java:60-181`), so Java
/// emits the shape with no fill style rather than tiling).
pub(super) fn swf_fill_from_paint(paint: &Paint, opacity: f32) -> Option<swf::FillStyle> {
    match paint {
        Paint::Color(c) => Some(swf::FillStyle::Color(swf_color(
            c.red, c.green, c.blue, opacity,
        ))),
        Paint::LinearGradient(g) => Some(swf::FillStyle::LinearGradient(swf_gradient(
            g.stops(),
            opacity,
        ))),
        Paint::RadialGradient(g) => {
            let dx = (g.fx() - g.cx()).abs();
            let dy = (g.fy() - g.cy()).abs();
            if dx > 0.01 || dy > 0.01 {
                Some(swf::FillStyle::FocalGradient {
                    gradient: swf_gradient(g.stops(), opacity),
                    focal_point: swf::Fixed8::from_f32(0.0),
                })
            } else {
                Some(swf::FillStyle::RadialGradient(swf_gradient(
                    g.stops(),
                    opacity,
                )))
            }
        }
        Paint::Pattern(_) => None,
    }
}

/// SWF `LineStyle` for a `usvg` stroke. Pattern paint keeps the Java
/// default: `LineStyleBuilder.build` (`LineStyleBuilder.java:41-52`)
/// sets a color only for `Color` paints, so a pattern stroke rides a
/// fully transparent linestyle at the stroke width. Dashed strokes
/// fall back to solid (Java parity: the SWF `LineStyle` has no dash
/// array and Batik's builder dropped them).
pub(super) fn line_style_for(stroke: &usvg::Stroke) -> Option<swf::LineStyle> {
    let fill = match stroke.paint() {
        Paint::Pattern(_) => swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        }),
        paint => swf_fill_from_paint(paint, stroke.opacity().get())?,
    };
    Some(
        swf::LineStyle::new()
            .with_width(swf::Twips::new((stroke.width().get() * 20.0).round() as i32))
            .with_fill_style(fill),
    )
}

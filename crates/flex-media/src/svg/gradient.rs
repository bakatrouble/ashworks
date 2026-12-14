#![allow(
    clippy::cast_possible_truncation,
    reason = "canvas-bounded gradient/twips values fit i32 fixed-point"
)]
//! SVG gradient → SWF gradient matrix, preserving the SVG rendering
//! contract rather than Java's lossy shortcut.
//!
//! Java's `FillStyleBuilder.objectBoundingBoxTransform`
//! (`FillStyleBuilder.java:190-223`) skips rotation when `mx == 0`,
//! ignores `gradientTransform`, centers every gradient on the shape
//! bounds, and drops non-`Color` strokes (`LineStyleBuilder.java:41-52`).
//! Those choices change the rendered gradient for vertical gradients,
//! transformed gradients, off-center gradients and gradient strokes.
//! This module instead maps SWF gradient coordinates to the exact
//! SVG gradient geometry: ratio 0 at `(x1,y1)` / circle center and
//! ratio 255 at `(x2,y2)` / circle radius, including `gradientTransform`.

/// Convert a usvg transform point (gradient coordinates → user units).
fn apply(t: usvg::Transform, x: f32, y: f32) -> (f32, f32) {
    (t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty)
}

/// Matrix mapping gradient-space x `0..32768` onto the segment
/// `p1 → p2` in twips, with gradient-space y mapped onto its
/// perpendicular (colors are constant along y for linear gradients).
fn segment_matrix(p1: (f32, f32), p2: (f32, f32)) -> swf::Matrix {
    let vx = (p2.0 - p1.0) * 20.0 / 32768.0;
    let vy = (p2.1 - p1.1) * 20.0 / 32768.0;
    let fixed = |v: f32| swf::Fixed16::from_bits((f64::from(v) * 65536.0).round_ties_even() as i32);
    swf::Matrix {
        a: fixed(vx),
        b: fixed(vy),
        c: fixed(-vy),
        d: fixed(vx),
        tx: swf::Twips::new((f64::from(p1.0) * 20.0).round_ties_even() as i32),
        ty: swf::Twips::new((f64::from(p1.1) * 20.0).round_ties_even() as i32),
    }
}

/// Linear gradient geometry: transform both endpoints into user
/// space, so vertical gradients keep their direction and
/// `gradientTransform` rotates/scales the gradient as authored.
pub(crate) fn linear_matrix(g: &usvg::LinearGradient, _width: f32, _height: f32) -> swf::Matrix {
    let t = g.transform();
    let p1 = apply(t, g.x1(), g.y1());
    let mut p2 = apply(t, g.x2(), g.y2());
    if (p2.0 - p1.0).abs() < 1e-6 && (p2.1 - p1.1).abs() < 1e-6 {
        // Degenerate vector: SVG treats the gradient as the color of
        // the last stop; a unit horizontal segment is a harmless
        // stand-in (all ratios collapse to that boundary).
        p2 = (p1.0 + 1.0, p1.1);
    }
    segment_matrix(p1, p2)
}

/// Radial gradient geometry: the center is the transformed `(cx,cy)`
/// and the gradient-space radius `16384` maps to `r` times the
/// transform linear part (shear and rotation included, unlike Java).
pub(crate) fn radial_matrix(g: &usvg::RadialGradient, _width: f32, _height: f32) -> swf::Matrix {
    let t = g.transform();
    let center = apply(t, g.cx(), g.cy());
    let r = g.r().get() * 20.0 / 16384.0;
    let fixed = |v: f32| swf::Fixed16::from_bits((f64::from(v) * 65536.0).round_ties_even() as i32);
    swf::Matrix {
        a: fixed(r * t.sx),
        b: fixed(r * t.ky),
        c: fixed(r * t.kx),
        d: fixed(r * t.sy),
        tx: swf::Twips::new((f64::from(center.0) * 20.0).round_ties_even() as i32),
        ty: swf::Twips::new((f64::from(center.1) * 20.0).round_ties_even() as i32),
    }
}

#![allow(
    clippy::cast_possible_truncation,
    reason = "canvas-bounded gradient matrices fit i32 fixed-point/twips"
)]
//! SVG gradient → SWF gradient matrix, mirroring Java's
//! `FillStyleBuilder.objectBoundingBoxTransform`
//! (`FillStyleBuilder.java:190-223`) and the radial diameter rule
//! (`FillStyleBuilder.java:132-159`).
//!
//! Java computes a matrix from the *shape geometry bounds* and the
//! gradient points, in this exact order: translate to the bounds
//! center, scale to the gradient square (`GRADIENT_SQUARE = 32768`,
//! `TWIPS_PER_PIXEL = 20`), then rotate by the angle of the gradient
//! vector. `MatrixBuilder.build` rounds each component with `Math.rint`
//! (`MatrixBuilder.java:37-55`). usvg resolves objectBoundingBox
//! coordinates into the gradient transform (raw points stay
//! normalized), which is the same representation Batik hands to
//! `FillStyleBuilder`, so the rules apply uniformly.

/// `objectBoundingBoxTransform` (`FillStyleBuilder.java:190-223`):
/// T(width/2, height/2) · S(scaleWidth·20/32768, scaleHeight·20/32768)
/// · R(angle), with `angle = atan(my/mx)` adjusted to 0..2π. A
/// vertical or degenerate vector (`mx == 0`) skips rotation.
pub(crate) fn obb_transform(
    width: f32,
    height: f32,
    scale_width: f32,
    scale_height: f32,
    vector: Option<(f32, f32)>,
) -> swf::Matrix {
    let fixed = |v: f64| swf::Fixed16::from_bits((v * 65536.0).round_ties_even() as i32);
    let twips = |v: f64| swf::Twips::new((v * 20.0).round_ties_even() as i32);
    let sx = f64::from(scale_width) * 20.0 / 32768.0;
    let sy = f64::from(scale_height) * 20.0 / 32768.0;
    let angle = match vector {
        Some((mx, my)) if mx != 0.0 => {
            let mx = f64::from(mx);
            let my = f64::from(my);
            let mut angle = (my / mx).atan();
            if mx < 0.0 {
                angle += std::f64::consts::PI;
            } else if my < 0.0 {
                angle += std::f64::consts::PI * 2.0;
            }
            angle
        }
        _ => 0.0,
    };
    let (cos, sin) = (angle.cos(), angle.sin());
    swf::Matrix {
        // SWF matrix: x' = a·x + c·y + tx, y' = b·x + d·y + ty.
        // Java S·R gives a=sx·cos, b=sy·sin, c=-sx·sin, d=sy·cos.
        a: fixed(sx * cos),
        b: fixed(sy * sin),
        c: fixed(-sx * sin),
        d: fixed(sy * cos),
        tx: twips(f64::from(width) / 2.0),
        ty: twips(f64::from(height) / 2.0),
    }
}

/// Linear gradient matrix: scale from geometry bounds, rotation from
/// the raw gradient vector (`LinearGradientPaint.getStartPoint` /
/// `getEndPoint` in `FillStyleBuilder.java:92-101`).
pub(crate) fn linear_matrix(g: &usvg::LinearGradient, width: f32, height: f32) -> swf::Matrix {
    obb_transform(
        width,
        height,
        width,
        height,
        Some((g.x2() - g.x1(), g.y2() - g.y1())),
    )
}

/// Radial gradient matrix: `diameter = 2·r`; outer extents are
/// diameter × transform scale (`FillStyleBuilder.java:139-145`).
/// usvg's gradient transform carries the objectBoundingBox scaling,
/// exactly like Batik's `RadialGradientPaint.getTransform()`.
pub(crate) fn radial_matrix(g: &usvg::RadialGradient, width: f32, height: f32) -> swf::Matrix {
    let diameter = g.r().get() * 2.0;
    let t = g.transform();
    obb_transform(width, height, diameter * t.sx, diameter * t.sy, None)
}

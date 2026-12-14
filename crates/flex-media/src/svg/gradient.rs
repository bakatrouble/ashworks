#![allow(
    clippy::cast_possible_truncation,
    reason = "canvas-bounded gradient/twips values fit i32 fixed-point"
)]
//! SVG gradient → SWF gradient geometry.
//!
//! SWF gradient space is the square `(-16384,-16384)..(+16384,+16384)`
//! (`GRADIENT_SQUARE = 32768`, half-dimension 16384; see the FXG port's
//! `fxg/gradient.rs` matrix builders, which translate by half the
//! gradient dimension and scale by 1/32768). Linear ratio 0 lives at
//! gradient x=-16384, ratio 255 at x=+16384, i.e. the *midpoint* of
//! the SVG endpoints maps to gradient origin. A radial gradient's
//! ratio 255 lives on the circle of radius 16384; its center maps to
//! gradient origin. Flash does support focal radial gradients —
//! `swf::FillStyle::FocalGradient` — despite the Java comment at
//! `FillStyleBuilder.java:136-138`.

/// Convert a usvg transform point (gradient coords → user units).
fn apply(t: usvg::Transform, x: f32, y: f32) -> (f32, f32) {
    (t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty)
}

fn fixed(v: f32) -> swf::Fixed16 {
    swf::Fixed16::from_bits((f64::from(v) * 65536.0).round_ties_even() as i32)
}

fn twips(v: f32) -> swf::Twips {
    swf::Twips::new((f64::from(v) * 20.0).round_ties_even() as i32)
}

/// True when the transformed linear vector has no extent: SVG renders
/// such a gradient as a solid fill of the last stop color.
pub(crate) fn linear_is_degenerate(g: &usvg::LinearGradient) -> bool {
    let t = g.transform();
    let dx = t.sx * (g.x2() - g.x1()) + t.kx * (g.y2() - g.y1());
    let dy = t.ky * (g.x2() - g.x1()) + t.sy * (g.y2() - g.y1());
    (dx * 20.0 / 32768.0).abs() < 0.0005 && (dy * 20.0 / 32768.0).abs() < 0.0005
}

/// Linear gradient matrix. Both endpoints and the perpendicular
/// direction are carried through the full affine gradient transform,
/// so nonuniform scale and shear survive. Gradient x=-16384 maps to
/// `(x1,y1)`, x=+16384 to `(x2,y2)`; the midpoint maps to origin.
pub(crate) fn linear_matrix(g: &usvg::LinearGradient) -> swf::Matrix {
    let t = g.transform();
    let dx = g.x2() - g.x1();
    let dy = g.y2() - g.y1();
    // Transform the axis and its perpendicular by the same affine
    // map: this retains shear and nonuniform scaling effects.
    let vx = t.sx * dx + t.kx * dy;
    let vy = t.ky * dx + t.sy * dy;
    let wx = -t.sx * dy + t.kx * dx;
    let wy = -t.ky * dy + t.sy * dx;
    let mid = apply(
        t,
        f32::midpoint(g.x1(), g.x2()),
        f32::midpoint(g.y1(), g.y2()),
    );
    swf::Matrix {
        a: fixed(vx * 20.0 / 32768.0),
        b: fixed(vy * 20.0 / 32768.0),
        c: fixed(wx * 20.0 / 32768.0),
        d: fixed(wy * 20.0 / 32768.0),
        tx: twips(mid.0),
        ty: twips(mid.1),
    }
}

/// Radial gradient geometry: the center at gradient origin, the
/// ellipse axes from the transformed radius, and an optional focal
/// point (Flash `FocalGradient`) when `fx/fy` differ from `cx/cy`.
pub(crate) struct RadialGeometry {
    pub matrix: swf::Matrix,
    pub focal_point: Option<f32>,
}

pub(crate) fn radial_geometry(gradient: &usvg::RadialGradient) -> RadialGeometry {
    let transform = gradient.transform();
    let center = apply(transform, gradient.cx(), gradient.cy());
    let radius = gradient.r().get();
    let scale = radius * 20.0 / 16384.0;
    let mut matrix = swf::Matrix {
        a: fixed(scale * transform.sx),
        b: fixed(scale * transform.ky),
        c: fixed(scale * transform.kx),
        d: fixed(scale * transform.sy),
        tx: twips(center.0),
        ty: twips(center.1),
    };
    let horizontal_focus_offset = transform.sx * (gradient.fx() - gradient.cx())
        + transform.kx * (gradient.fy() - gradient.cy());
    let vertical_focus_offset = transform.ky * (gradient.fx() - gradient.cx())
        + transform.sy * (gradient.fy() - gradient.cy());
    let distance = horizontal_focus_offset.hypot(vertical_focus_offset);
    if distance <= 1e-6 || radius <= 1e-6 {
        return RadialGeometry {
            matrix,
            focal_point: None,
        };
    }
    // Rotate the gradient matrix so the focal direction aligns with
    // SWF's focal x-axis, then express the focus as a fraction of
    // the ellipse radius in that direction.
    let (cosine, sine) = (
        f64::from(horizontal_focus_offset / distance),
        f64::from(vertical_focus_offset / distance),
    );
    let (scale_x, skew_y, skew_x, scale_y) = (
        f64::from(matrix.a.get()) / 65536.0,
        f64::from(matrix.b.get()) / 65536.0,
        f64::from(matrix.c.get()) / 65536.0,
        f64::from(matrix.d.get()) / 65536.0,
    );
    // R(-angle) · M, with R rows (cos, sin), (-sin, cos).
    let rotated_a = cosine * scale_x + sine * skew_y;
    let rotated_b = -sine * scale_x + cosine * skew_y;
    let rotated_c = cosine * skew_x + sine * scale_y;
    let rotated_d = -sine * skew_x + cosine * scale_y;
    matrix.a = fixed(rotated_a as f32);
    matrix.b = fixed(rotated_b as f32);
    matrix.c = fixed(rotated_c as f32);
    matrix.d = fixed(rotated_d as f32);
    // Radius of the transformed ellipse along the (now x) focus
    // direction: |M₁ · (1,0)| in twips.
    let radius_dir = (rotated_a.hypot(rotated_b) * 16384.0) as f32;
    let focal = (f64::from(distance) * 20.0 / f64::from(radius_dir)).clamp(-0.996, 0.996) as f32;
    RadialGeometry {
        matrix,
        focal_point: Some(focal),
    }
}

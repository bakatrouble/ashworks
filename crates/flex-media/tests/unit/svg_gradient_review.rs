//! Independent checks for the two review blockers:
//! - small but representable linear spans must not become solid fills;
//! - SWF focal position must map to the transformed SVG focus while
//!   the ellipse survives rotation/affine transforms.
use flex_media::svg::*;

const STOPS: &str = r#"<stop offset="0" stop-color="white"/><stop offset="1" stop-color="black"/>"#;

fn doc(defs: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><defs>{defs}</defs><rect width="10" height="10" fill="url(#lg)"/></svg>"#
    )
}

fn first_fill(svg: &str) -> swf::FillStyle {
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    build.shapes[0].styles.fill_styles[0].clone()
}

/// Invert the emitted matrix (SWF gradient space is ±16384).
fn ratio(matrix: swf::Matrix, px: f32, py: f32) -> f64 {
    let (scale_x, skew_y, skew_x, scale_y) = (
        f64::from(matrix.a.get()),
        f64::from(matrix.b.get()),
        f64::from(matrix.c.get()),
        f64::from(matrix.d.get()),
    );
    let (x, y) = (
        f64::from(px) * 20.0 - f64::from(matrix.tx.get()),
        f64::from(py) * 20.0 - f64::from(matrix.ty.get()),
    );
    let det = scale_x * scale_y - skew_y * skew_x;
    ((x * scale_y - y * skew_x) * 65536.0 / det) / 32768.0 + 0.5
}

/// Where the SWF focal point lands relative to the gradient center,
/// in user pixels: gradient x = focal_point·16384 mapped by the matrix.
fn focal_offset(fill: &swf::FillStyle) -> (f64, f64) {
    let swf::FillStyle::FocalGradient {
        gradient,
        focal_point,
    } = fill
    else {
        panic!("focal gradient expected: {fill:?}");
    };
    let x_grad = f64::from(focal_point.get()) / 256.0 * 16384.0;
    (
        f64::from(gradient.matrix.a.get()) * x_grad / 65536.0 / 20.0,
        f64::from(gradient.matrix.b.get()) * x_grad / 65536.0 / 20.0,
    )
}

#[test]
fn small_nonrepresentable_only_when_fixed_bits_are_zero() {
    // 0.5 px is representable: SWF fixed16 has 40 bits per pixel
    // (20·65536/32768). Old threshold treated any span < 0.8192 px
    // as degenerate and emitted a solid last-stop fill.
    let svg = doc(&format!(
        r#"<linearGradient id="lg" gradientUnits="userSpaceOnUse" x1="0" y1="5" x2="0.5" y2="5">{STOPS}</linearGradient>"#
    ));
    let fill = first_fill(&svg);
    let swf::FillStyle::LinearGradient(g) = &fill else {
        panic!("small span must stay a gradient: {fill:?}");
    };
    let m = g.matrix;
    assert!((ratio(m, 0.0, 5.0)).abs() < 0.01);
    assert!((ratio(m, 0.25, 5.0) - 0.5).abs() < 0.01);
    assert!((ratio(m, 0.5, 5.0) - 1.0).abs() < 0.01);

    // A truly zero-length span still collapses to the last stop.
    let svg = doc(
        r#"<linearGradient id="lg" gradientUnits="userSpaceOnUse" x1="0.25" y1="5" x2="0.25" y2="5"><stop offset="0" stop-color="white"/><stop offset="1" stop-color="blue"/></linearGradient>"#,
    );
    assert_eq!(
        first_fill(&svg),
        swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255
        })
    );
}

#[test]
fn vertical_focus_points_positive_y() {
    let svg = doc(&format!(
        r#"<radialGradient id="lg" cx="0.5" cy="0.5" r="0.5" fx="0.5" fy="0.75">{STOPS}</radialGradient>"#
    ));
    let fill = first_fill(&svg);
    let (dx, dy) = focal_offset(&fill);
    assert!(dx.abs() < 0.02, "dx={dx}");
    assert!((dy - 2.5).abs() < 0.02, "dy should be +2.5 px, got {dy}");
}

#[test]
fn focal_survives_affine_transform() {
    // objectBoundingBox on a 10x10 rect: gradientTransform=matrix(2,0.5,0.5,1)
    // gives L=[[20,5],[5,10]]; focus offset (0.25,0) px maps to (5,1.25) px.
    let svg = doc(&format!(
        r#"<radialGradient id="lg" cx="0.5" cy="0.5" r="0.5" fx="0.75" fy="0.5" gradientTransform="matrix(2,0.5,0.5,1,0,0)">{STOPS}</radialGradient>"#
    ));
    let fill = first_fill(&svg);
    let (dx, dy) = focal_offset(&fill);
    assert!((dx - 5.0).abs() < 0.05, "dx={dx}");
    assert!((dy - 1.25).abs() < 0.05, "dy={dy}");
    // The ellipse remains affine-transformed (nonzero shear terms).
    let swf::FillStyle::FocalGradient { gradient, .. } = &fill else {
        panic!("focal expected");
    };
    assert!(gradient.matrix.b.get() != 0 && gradient.matrix.c.get() != 0);
}

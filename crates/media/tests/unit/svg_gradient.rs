//! SVG gradient semantics, validated by spec-derived *sampling* rather
//! than by echoing the matrix coefficients the implementation wrote.
//!
//! SWF gradient space is (-16384,+16384) in both axes: linear ratio 0
//! lives at x=-16384 and ratio 255 at x=+16384; radial ratio 255
//! lives on the circle of radius 16384. The tests invert the emitted
//! matrix to recover the ratio at the SVG start/mid/end points.
use ash_media::svg::*;
use std::f32::consts::FRAC_1_SQRT_2;

const STOPS: &str = r#"<stop offset="0" stop-color="white"/><stop offset="1" stop-color="black"/>"#;

fn build(svg: &str) -> SvgSwfSprite {
    svg_to_swf(svg.as_bytes(), 1, 1).expect("emit")
}

fn doc(defs: &str, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10"><defs>{defs}</defs>{body}</svg>"#
    )
}

fn gradient(svg: &str) -> swf::Gradient {
    let b = build(svg);
    match &b.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::LinearGradient(g)
        | swf::FillStyle::RadialGradient(g)
        | swf::FillStyle::FocalGradient { gradient: g, .. } => g.clone(),
        other => panic!("gradient expected, got {other:?}"),
    }
}

/// Invert the SWF gradient matrix and return the gradient x/radius
/// coordinate for a user-space point given in pixels.
fn sample_x(matrix: swf::Matrix, px: f32, py: f32) -> f64 {
    let (scale_x, skew_y, skew_x, scale_y) = (
        f64::from(matrix.a.get()),
        f64::from(matrix.b.get()),
        f64::from(matrix.c.get()),
        f64::from(matrix.d.get()),
    );
    let (user_x, user_y) = (
        f64::from(px) * 20.0 - f64::from(matrix.tx.get()),
        f64::from(py) * 20.0 - f64::from(matrix.ty.get()),
    );
    let determinant = scale_x * scale_y - skew_y * skew_x;
    assert!(
        determinant.abs() > 1e-9,
        "singular gradient matrix: {matrix:?}"
    );
    ((user_x * scale_y - user_y * skew_x) * 65536.0 / determinant) / 32768.0 + 0.5
}

fn sample_ratio(matrix: swf::Matrix, px: f32, py: f32) -> f64 {
    sample_x(matrix, px, py).clamp(0.0, 1.0)
}

fn assert_stops(svg: &str, start: (f32, f32), mid: (f32, f32), end: (f32, f32)) {
    let g = gradient(svg);
    let s = sample_ratio(g.matrix, start.0, start.1);
    let m = sample_ratio(g.matrix, mid.0, mid.1);
    let e = sample_ratio(g.matrix, end.0, end.1);
    assert!((s - 0.0).abs() < 0.01, "start ratio {s}");
    assert!((m - 0.5).abs() < 0.01, "mid ratio {m}");
    assert!((e - 1.0).abs() < 0.01, "end ratio {e}");
}

#[test]
fn horizontal_and_vertical_gradients_sample_start_mid_end() {
    for (attrs, start, mid, end) in [
        (
            r#"x1="0" y1="0" x2="1" y2="0""#,
            (0.0, 5.0),
            (5.0, 5.0),
            (10.0, 5.0),
        ),
        (
            r#"x1="0" y1="0" x2="0" y2="1""#,
            (5.0, 0.0),
            (5.0, 5.0),
            (5.0, 10.0),
        ),
    ] {
        let svg = doc(
            &format!(r#"<linearGradient id="lg" {attrs}>{STOPS}</linearGradient>"#),
            r#"<rect width="10" height="10" fill="url(#lg)"/>"#,
        );
        assert_stops(&svg, start, mid, end);
    }
}

#[test]
fn reversed_gradient_samples_start_mid_end() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg" x1="1" y1="0" x2="0" y2="0">{STOPS}</linearGradient>"#),
        r#"<rect width="10" height="10" fill="url(#lg)"/>"#,
    );
    assert_stops(&svg, (10.0, 5.0), (5.0, 5.0), (0.0, 5.0));
}

#[test]
fn affine_shear_and_nonuniform_scale_survive() {
    // gradientTransform matrix(2,0.5,0.5,1) on a unit horizontal
    // vector in a 10x10 bbox maps (0,0)→(0,0), (1,0)→(20,5) px.
    // A perpendicular unit maps to (5,10) px — sample a point one
    // gradient-y step from the start to confirm shear is preserved.
    let svg = doc(
        &format!(
            r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0" gradientTransform="matrix(2,0.5,0.5,1,0,0)">{STOPS}</linearGradient>"#
        ),
        r#"<rect width="10" height="10" fill="url(#lg)"/>"#,
    );
    assert_stops(&svg, (0.0, 0.0), (10.0, 2.5), (20.0, 5.0));
    let matrix = gradient(&svg).matrix;
    // Gradient y axis (0,16384) must land at the transformed
    // perpendicular direction (5,10) px, not an axis-aligned guess.
    let dx = f64::from(matrix.c.get()) * 16384.0 / 65536.0;
    let dy = f64::from(matrix.d.get()) * 16384.0 / 65536.0;
    assert!((dx - 50.0).abs() < 1.0, "{dx}");
    assert!((dy - 100.0).abs() < 1.0, "{dy}");
}

#[test]
fn rotated_gradient_transform_samples_at_transformed_points() {
    let svg = doc(
        &format!(
            r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0" gradientTransform="rotate(45)">{STOPS}</linearGradient>"#
        ),
        r#"<rect width="10" height="10" fill="url(#lg)"/>"#,
    );
    let center = 5.0_f32 * FRAC_1_SQRT_2;
    assert_stops(
        &svg,
        (0.0, 0.0),
        (center, center),
        (2.0 * center, 2.0 * center),
    );
}

#[test]
fn degenerate_gradient_becomes_solid_last_stop() {
    let svg = doc(
        r#"<linearGradient id="lg" x1="0.5" y1="0" x2="0.5" y2="0"><stop offset="0" stop-color="white"/><stop offset="1" stop-color="blue"/></linearGradient>"#,
        r#"<rect width="10" height="10" fill="url(#lg)"/>"#,
    );
    let b = build(&svg);
    assert_eq!(
        b.shapes[0].styles.fill_styles,
        vec![swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255
        })]
    );
}

#[test]
fn radial_samples_center_and_radius() {
    let svg = doc(
        &format!(r#"<radialGradient id="rg" cx="0.25" cy="0.5" r="0.25">{STOPS}</radialGradient>"#),
        r#"<rect width="10" height="10" fill="url(#rg)"/>"#,
    );
    let matrix = gradient(&svg).matrix;
    let ratio = |x, y| (sample_x(matrix, x, y) - 0.5) * 2.0; // radial center -> 0, radius -> 1
    assert!(ratio(2.5, 5.0).abs() < 0.01);
    assert!((ratio(3.75, 5.0) - 0.5).abs() < 0.01);
    assert!((ratio(5.0, 5.0) - 1.0).abs() < 0.01);
}

#[test]
fn focal_gradient_supports_offset_focus() {
    // Flash supports focal gradients (swf::FillStyle::FocalGradient;
    // the FXG port emits it in fxg/paint.rs). Java's comment that
    // Flash has no focal point is outdated.
    let svg = doc(
        &format!(
            r#"<radialGradient id="rg" cx="0.5" cy="0.5" r="0.5" fx="0.75" fy="0.5">{STOPS}</radialGradient>"#
        ),
        r#"<rect width="10" height="10" fill="url(#rg)"/>"#,
    );
    let b = build(&svg);
    match &b.shapes[0].styles.fill_styles[0] {
        swf::FillStyle::FocalGradient { focal_point, .. } => assert!(
            (f64::from(focal_point.get()) / 256.0 - 0.5).abs() < 0.02,
            "focal {:?} get={}",
            focal_point,
            focal_point.get()
        ),
        other => panic!("focal gradient expected, got {other:?}"),
    }
}

fn gradient_fields(svg: &str) -> swf::Gradient {
    gradient(svg)
}

#[test]
fn linear_spread_method_maps_to_swf_spread() {
    for (attr, want) in [
        ("", swf::GradientSpread::Pad),
        (r#" spreadMethod="reflect""#, swf::GradientSpread::Reflect),
        (r#" spreadMethod="repeat""#, swf::GradientSpread::Repeat),
        (r#" spreadMethod="pad""#, swf::GradientSpread::Pad),
    ] {
        let svg = doc(
            &format!(
                r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0"{attr}>{STOPS}</linearGradient>"#
            ),
            RECT_FILL,
        );
        assert_eq!(gradient_fields(&svg).spread, want, "attr: {attr}");
    }
}

#[test]
fn radial_spread_method_maps_to_swf_spread() {
    let svg = doc(
        &format!(
            r#"<radialGradient id="rg" cx="0.5" cy="0.5" r="0.5" spreadMethod="repeat">{STOPS}</radialGradient>"#
        ),
        RECT_FILL_RADIAL,
    );
    assert_eq!(gradient_fields(&svg).spread, swf::GradientSpread::Repeat);
}

#[test]
fn color_interpolation_maps_to_swf_interpolation() {
    // Absent and explicit sRGB stay Rgb; explicit linearRGB is
    // representable as SWF LinearRgb and must not be dropped.
    for (attr, want) in [
        ("", swf::GradientInterpolation::Rgb),
        (
            r#" color-interpolation="sRGB""#,
            swf::GradientInterpolation::Rgb,
        ),
        (
            r#" color-interpolation="linearRGB""#,
            swf::GradientInterpolation::LinearRgb,
        ),
    ] {
        let svg = doc(
            &format!(
                r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0"{attr}>{STOPS}</linearGradient>"#
            ),
            RECT_FILL,
        );
        assert_eq!(gradient_fields(&svg).interpolation, want, "attr: {attr}");
    }
}

#[test]
fn gradient_stroke_carries_spread_and_interpolation() {
    let svg = doc(
        &format!(
            r#"<linearGradient id="lg" spreadMethod="reflect" color-interpolation="linearRGB">{STOPS}</linearGradient>"#
        ),
        r#"<rect x="2" y="2" width="6" height="6" fill="none" stroke="url(#lg)" stroke-width="2"/>"#,
    );
    let b = build(&svg);
    let swf::FillStyle::LinearGradient(g) = b.shapes[0].styles.line_styles[0].fill_style() else {
        panic!("gradient stroke lost");
    };
    assert_eq!(g.spread, swf::GradientSpread::Reflect);
    assert_eq!(g.interpolation, swf::GradientInterpolation::LinearRgb);
}

const RECT_FILL: &str = r#"<rect width="10" height="10" fill="url(#lg)"/>"#;
const RECT_FILL_RADIAL: &str = r#"<rect width="10" height="10" fill="url(#rg)"/>"#;

#[test]
fn gradient_stroke_stays_visible_and_samples() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg">{STOPS}</linearGradient>"#),
        r#"<rect x="2" y="2" width="6" height="6" fill="none" stroke="url(#lg)" stroke-width="2"/>"#,
    );
    let b = build(&svg);
    assert_eq!(b.shapes[0].version, 4);
    let line = &b.shapes[0].styles.line_styles[0];
    let swf::FillStyle::LinearGradient(g) = line.fill_style() else {
        panic!("gradient stroke lost: {:?}", line.fill_style());
    };
    let s = sample_ratio(g.matrix, 2.0, 2.0);
    let e = sample_ratio(g.matrix, 8.0, 2.0);
    assert!(s < 0.01 && e > 0.99, "{s},{e}");
}

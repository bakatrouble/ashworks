//! SVG gradient semantics tests (`flex_media::svg`, public API only).
//!
//! Assertions are derived from the SVG gradient model, not from
//! Java's lossy `FillStyleBuilder`: ratio 0 must land at the
//! transformed `(x1,y1)` (or radial center), ratio 255 at the
//! transformed `(x2,y2)` (or radial radius), `gradientTransform`
//! must rotate/scale the gradient, and gradient strokes must stay
//! visible as a DefineShape4 complex line style.
use flex_media::svg::*;

const STOPS: &str = r#"<stop offset="0" stop-color="white"/><stop offset="1" stop-color="black"/>"#;

fn gradient_fill(svg: &str) -> swf::FillStyle {
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    let shape = build
        .shapes
        .first()
        .unwrap_or_else(|| panic!("no shapes: {build:?}"));
    shape.styles.fill_styles[0].clone()
}

fn matrix(fill: &swf::FillStyle) -> swf::Matrix {
    match fill {
        swf::FillStyle::LinearGradient(g) | swf::FillStyle::RadialGradient(g) => g.matrix,
        other => panic!("gradient expected, got {other:?}"),
    }
}

fn bits(m: swf::Matrix) -> (i32, i32, i32, i32, i32, i32) {
    (
        m.a.get(),
        m.b.get(),
        m.c.get(),
        m.d.get(),
        m.tx.get(),
        m.ty.get(),
    )
}

/// Where SWF gradient ratio 255 lands, in twips: ratio 0 is the
/// matrix translation `(tx,ty)`, ratio 255 is at gradient-space
/// x=32768 → `(tx + a·32768, ty + b·32768)` in fixed16 units.
fn ratio255_twips(m: swf::Matrix) -> (f64, f64) {
    (
        f64::from(m.tx.get()) + f64::from(m.a.get()) * 32768.0 / 65536.0,
        f64::from(m.ty.get()) + f64::from(m.b.get()) * 32768.0 / 65536.0,
    )
}

fn doc(defs: &str, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10"><defs>{defs}</defs>{body}</svg>"#
    )
}

#[test]
fn horizontal_gradient_starts_at_x1_not_bounds_center() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0">{STOPS}</linearGradient>"#),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
    );
    let fill = gradient_fill(&svg);
    assert!(
        matches!(fill, swf::FillStyle::LinearGradient(_)),
        "{fill:?}"
    );
    let m = matrix(&fill);
    // Java centered it at (100,100) twips; SVG ratio 0 must be (0,0).
    assert_eq!((m.tx.get(), m.ty.get()), (0, 0));
    assert_eq!(ratio255_twips(m), (200.0, 0.0)); // 10 px = 200 twips
}

#[test]
fn vertical_gradient_runs_top_to_bottom() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg" x1="0" y1="0" x2="0" y2="1">{STOPS}</linearGradient>"#),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
    );
    let m = matrix(&gradient_fill(&svg));
    // Java skipped rotation for mx==0 and emitted a horizontal matrix;
    // the rendered gap must still be vertical: (0,0) → (0,200) twips.
    assert_eq!(bits(m).0, 0, "vertical gradient must not be horizontal");
    assert_eq!(ratio255_twips(m), (0.0, 200.0));
}

#[test]
fn reversed_gradient_starts_at_its_own_x1() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg" x1="1" y1="0" x2="0" y2="0">{STOPS}</linearGradient>"#),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
    );
    let m = matrix(&gradient_fill(&svg));
    assert_eq!((m.tx.get(), m.ty.get()), (200, 0));
    assert_eq!(ratio255_twips(m), (0.0, 0.0));
}

#[test]
fn nonuniform_geometry_uses_gradient_extent() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg">{STOPS}</linearGradient>"#),
        r#"<rect x="2" y="2" width="6" height="6" fill="url(#lg)"/>"#,
    );
    let m = matrix(&gradient_fill(&svg));
    // Gradient coordinates are relative to the shape's own bbox:
    // ratio 0 at the bbox origin (2,2) px, ratio 255 at (8,2) px.
    assert_eq!((m.tx.get(), m.ty.get()), (40, 40));
    assert_eq!(ratio255_twips(m), (160.0, 40.0));
}

#[test]
fn gradient_transform_rotates_and_scales_the_gradient() {
    let svg = doc(
        &format!(
            r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0" gradientTransform="rotate(45)">{STOPS}</linearGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
    );
    let m = matrix(&gradient_fill(&svg));
    // objectBoundingBox scale 10 × rotate45: vector (0,0)→(10,0)
    // becomes (7.071,7.071) px = (141.4,141.4) twips. Java ignored
    // gradientTransform and kept (200,0).
    let (x, y) = ratio255_twips(m);
    assert!(
        (x - 141.42).abs() < 1.0 && (y - 141.42).abs() < 1.0,
        "{x},{y}"
    );

    let svg = doc(
        &format!(
            r#"<linearGradient id="lg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="10" y2="0" gradientTransform="translate(5,0)">{STOPS}</linearGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
    );
    let m = matrix(&gradient_fill(&svg));
    assert_eq!((m.tx.get(), m.ty.get()), (100, 0));
    assert_eq!(ratio255_twips(m), (300.0, 0.0));
}

#[test]
fn radial_gradient_uses_center_and_radius() {
    let svg = doc(
        &format!(
            r#"<radialGradient id="rg" cx="0.25" cy="0.75" r="0.25">{STOPS}</radialGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#rg)"/>"#,
    );
    let fill = gradient_fill(&svg);
    assert!(matches!(fill, swf::FillStyle::RadialGradient(_)));
    let m = matrix(&fill);
    // Java placed every radial at the bounds center (100,100);
    // SVG center (2.5,7.5) px = (50,150) twips, radius 2.5 px.
    assert_eq!((m.tx.get(), m.ty.get()), (50, 150));
    let radius_twips = f64::from(m.a.get()) * 16384.0 / 65536.0;
    assert_eq!(radius_twips, 50.0);
}

#[test]
fn radial_transform_shear_is_preserved() {
    let svg = doc(
        &format!(
            r#"<radialGradient id="rg" cx="0.5" cy="0.5" r="0.5" gradientTransform="rotate(30) scale(2,1)">{STOPS}</radialGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#rg)"/>"#,
    );
    let m = matrix(&gradient_fill(&svg));
    // Java kept only sx/sy, dropping shear; the ellipse must rotate.
    assert_ne!(m.b.get(), 0);
    assert_ne!(m.c.get(), 0);
}

#[test]
fn gradient_stroke_is_visible_as_define_shape4() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg">{STOPS}</linearGradient>"#),
        r#"<rect x="2" y="2" width="6" height="6" fill="none" stroke="url(#lg)" stroke-width="2"/>"#,
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    let shape = &build.shapes[0];
    assert_eq!(shape.version, 4, "complex line style needs DefineShape4");
    assert_eq!(shape.styles.line_styles.len(), 1);
    let fill = shape.styles.line_styles[0].fill_style();
    assert!(
        matches!(fill, swf::FillStyle::LinearGradient(_)),
        "gradient stroke must stay visible: {fill:?}"
    );
    let m = matrix(fill);
    assert_eq!((m.tx.get(), m.ty.get()), (40, 40));
    assert_eq!(ratio255_twips(m), (160.0, 40.0));
    assert_eq!(shape.styles.line_styles[0].width().get(), 40);
}

#[test]
fn color_strokes_stay_shape3_and_pattern_strokes_transparent() {
    let color = doc(
        &format!(r#"<linearGradient id="lg">{STOPS}</linearGradient>"#),
        r#"<rect x="2" y="2" width="6" height="6" fill="none" stroke="blue" stroke-width="2"/>"#,
    );
    let build = svg_to_swf(color.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes[0].version, 3);

    let pattern = doc(
        r#"<pattern id="pat" width="4" height="4"><rect width="4" height="4" fill="gray"/></pattern>"#,
        r#"<rect x="2" y="2" width="6" height="6" fill="none" stroke="url(#pat)" stroke-width="2"/>"#,
    );
    let build = svg_to_swf(pattern.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes[0].version, 3);
    assert_eq!(
        build.shapes[0].styles.line_styles[0].fill_style(),
        &swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        })
    );
}

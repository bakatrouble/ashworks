//! SVG gradient matrix tests (`flex_media::svg`, public API only).
//!
//! Java rule (`FillStyleBuilder.java:190-223`): T(bounds center) ·
//! S(bounds·20/32768) · R(angle of gradient vector); radial uses
//! diameter·transform scales, no focal point. Gradient strokes ride
//! transparent line styles (`LineStyleBuilder.java:41-52`).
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

fn doc(defs: &str, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10"><defs>{defs}</defs>{body}</svg>"#
    )
}

#[test]
fn linear_horizontal_uses_java_obb_matrix() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0">{STOPS}</linearGradient>"#),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
    );
    let fill = gradient_fill(&svg);
    assert!(
        matches!(fill, swf::FillStyle::LinearGradient(_)),
        "{fill:?}"
    );
    // 10·20/32768 = 0.0061035156 → 400 fixed16 bits; translate
    // (5,5) px → 100 twips.
    assert_eq!(bits(matrix(&fill)), (400, 0, 0, 400, 100, 100));
}

#[test]
fn linear_diagonal_rotates_by_vector_angle() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="1">{STOPS}</linearGradient>"#),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
    );
    let m = bits(matrix(&gradient_fill(&svg)));
    // 400·cos45 = 283, sin = ±283.
    assert_eq!(m, (283, 283, -283, 283, 100, 100));
}

#[test]
fn linear_vertical_and_degenerate_skip_rotation() {
    for defs in [
        format!(r#"<linearGradient id="lg" x1="0" y1="1" x2="0" y2="0">{STOPS}</linearGradient>"#),
        format!(
            r#"<linearGradient id="lg" x1="0.5" y1="0" x2="0.5" y2="1">{STOPS}</linearGradient>"#
        ),
    ] {
        let svg = doc(
            &defs,
            r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
        );
        assert_eq!(
            bits(matrix(&gradient_fill(&svg))),
            (400, 0, 0, 400, 100, 100)
        );
    }
}

#[test]
fn matrix_follows_geometry_bounds_not_document_size() {
    // 6x6 shape at (2,2): scale 6·20/32768 = 0.0036621094 (240 bits),
    // translate to the *bounds center* 3 px → 60 twips.
    let svg = doc(
        &format!(r#"<linearGradient id="lg">{STOPS}</linearGradient>"#),
        r#"<rect x="2" y="2" width="6" height="6" fill="url(#lg)"/>"#,
    );
    assert_eq!(bits(matrix(&gradient_fill(&svg))), (240, 0, 0, 240, 60, 60));

    // Non-uniform 10x4: scale y = 4·20/32768 = 0.0024414062 (160 bits).
    let svg = doc(
        &format!(r#"<linearGradient id="lg">{STOPS}</linearGradient>"#),
        r#"<rect x="0" y="0" width="10" height="4" fill="url(#lg)"/>"#,
    );
    assert_eq!(
        bits(matrix(&gradient_fill(&svg))),
        (400, 0, 0, 160, 100, 40)
    );
}

#[test]
fn gradient_transform_is_ignored_for_linear_angle() {
    for xform in ["rotate(45)", "scale(2,1)", "translate(5,0)"] {
        let svg = doc(
            &format!(
                r#"<linearGradient id="lg" x1="0" y1="0" x2="1" y2="0" gradientTransform="{xform}">{STOPS}</linearGradient>"#
            ),
            r#"<rect x="0" y="0" width="10" height="10" fill="url(#lg)"/>"#,
        );
        assert_eq!(
            bits(matrix(&gradient_fill(&svg))),
            (400, 0, 0, 400, 100, 100)
        );
    }
}

#[test]
fn user_space_points_supply_the_angle_and_extent() {
    // x1=0,y1=0 → x2=10,y2=4: atan(0.4), bounds 10x4.
    let svg = doc(
        &format!(
            r#"<linearGradient id="lg" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="10" y2="4">{STOPS}</linearGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="4" fill="url(#lg)"/>"#,
    );
    let m = bits(matrix(&gradient_fill(&svg)));
    // 10·20/32768 = 400, 4·20/32768 = 160; cos≈0.9285 → a≈371,
    // sin≈0.3714 → b≈59, c≈-149, d≈149.
    assert_eq!(m, (371, 59, -149, 149, 100, 40));
}

#[test]
fn radial_never_emits_focal() {
    let svg = doc(
        &format!(
            r#"<radialGradient id="rg" cx="0.5" cy="0.5" r="0.5" fx="0.25" fy="0.25">{STOPS}</radialGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#rg)"/>"#,
    );
    let fill = gradient_fill(&svg);
    assert!(
        matches!(fill, swf::FillStyle::RadialGradient(_)),
        "focal must never be emitted: {fill:?}"
    );
    assert_eq!(bits(matrix(&fill)), (400, 0, 0, 400, 100, 100));
}

#[test]
fn radial_diameter_uses_transform_scales() {
    let svg = doc(
        &format!(
            r#"<radialGradient id="rg" cx="0.5" cy="0.5" r="0.5" gradientTransform="scale(2,1)">{STOPS}</radialGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#rg)"/>"#,
    );
    assert_eq!(
        bits(matrix(&gradient_fill(&svg))),
        (800, 0, 0, 400, 100, 100)
    );

    let svg = doc(
        &format!(
            r#"<radialGradient id="rg" gradientUnits="userSpaceOnUse" cx="5" cy="5" r="5" gradientTransform="rotate(30) scale(2,1)">{STOPS}</radialGradient>"#
        ),
        r#"<rect x="0" y="0" width="10" height="10" fill="url(#rg)"/>"#,
    );
    let m = bits(matrix(&gradient_fill(&svg)));
    // diameter 10 · scale 2·cos30 -> 693 fixed bits; ·cos30 -> 346.
    assert_eq!(m.0, 693);
    assert_eq!(m.3, 346);
}

#[test]
fn gradient_stroke_is_transparent_linestyle() {
    let svg = doc(
        &format!(r#"<linearGradient id="lg">{STOPS}</linearGradient>"#),
        r#"<rect x="2" y="2" width="6" height="6" fill="none" stroke="url(#lg)" stroke-width="2"/>"#,
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    let shape = &build.shapes[0];
    assert_eq!(shape.styles.line_styles.len(), 1);
    assert_eq!(
        shape.styles.line_styles[0].fill_style(),
        &swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        })
    );
    assert_eq!(shape.styles.line_styles[0].width().get(), 40);
}

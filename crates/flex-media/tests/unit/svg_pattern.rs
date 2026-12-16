//! Unit tests for SVG pattern paints (`flex_media::svg`, public API only).
//! Java rule: Batik `PatternPaint` has no `FillStyleBuilder` branch
//! (`FillStyleBuilder.java:60-181`) and pattern strokes keep the default
//! transparent `LineStyle` (`LineStyleBuilder.java:41-52`).
use flex_media::svg::*;

const PATTERN_DEFS: &str = r#"<defs><pattern id="pat" width="10" height="10" patternUnits="userSpaceOnUse"><rect width="10" height="10" fill="gray"/></pattern></defs>"#;

#[test]
fn pattern_fill_emits_no_fill_shape() {
    // Java: Batik pattern paint is `PatternPaint`, which has no branch in
    // `FillStyleBuilder.build` (`FillStyleBuilder.java:60-181`), so the
    // fill comes back null and `ShapeWithStyleBuilder` (`:48-49,68-72`)
    // emits the shape with no fill style selected — never dropped.
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{PATTERN_DEFS}<rect x="0" y="0" width="10" height="10" fill="url(#pat)"/></svg>"#
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert!(build.gates.is_empty(), "gates: {:?}", build.gates);
    assert_eq!(build.shapes.len(), 1);
    assert_eq!(build.placements.len(), 1);
    let shape = &build.shapes[0];
    assert!(
        shape.styles.fill_styles.is_empty(),
        "pattern fill must carry no fill style"
    );
    assert!(shape.styles.line_styles.is_empty());
    let swf::ShapeRecord::StyleChange(first) = &shape.shape[0] else {
        panic!("first record must be a style change");
    };
    assert_eq!(
        first.fill_style_0, None,
        "no fill style selected for pattern paint"
    );
    assert_eq!(shape.shape_bounds.x_min.get(), 0);
    assert_eq!(shape.shape_bounds.x_max.get(), 200);
}

#[test]
fn pattern_stroke_emits_transparent_linestyle() {
    // Java: `LineStyleBuilder.build` (`LineStyleBuilder.java:41-52`) only
    // sets a color for `Color` paints; a pattern stroke keeps the default
    // color 0 but takes its width from the `BasicStroke`.
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{PATTERN_DEFS}<rect x="2" y="2" width="6" height="6" fill="none" stroke="url(#pat)" stroke-width="2"/></svg>"#
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert!(build.gates.is_empty(), "gates: {:?}", build.gates);
    assert_eq!(build.shapes.len(), 1);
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

#[test]
fn pattern_fill_keeps_solid_stroke_shape() {
    // Java lowers fill and stroke as separate shapes (`fill` then
    // `stroke` calls): a pattern fill degenerates, the solid stroke
    // still emits its own shape.
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{PATTERN_DEFS}<rect x="2" y="2" width="6" height="6" fill="url(#pat)" stroke="blue" stroke-width="2"/></svg>"#
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 2);
    assert!(build.shapes[0].styles.fill_styles.is_empty());
    assert_eq!(build.shapes[1].styles.line_styles.len(), 1);
    assert_eq!(
        build.shapes[1].styles.line_styles[0].fill_style(),
        &swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 255,
            a: 255
        })
    );
}

#[test]
fn pattern_stroke_keeps_solid_fill_shape() {
    // Symmetric case: the solid fill emits normally; only the pattern
    // stroke degenerates to the default transparent line style.
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{PATTERN_DEFS}<rect x="2" y="2" width="6" height="6" fill="red" stroke="url(#pat)" stroke-width="2"/></svg>"#
    );
    let build = svg_to_swf(svg.as_bytes(), 1, 1).expect("emit");
    assert_eq!(build.shapes.len(), 2);
    assert_eq!(
        build.shapes[0].styles.fill_styles,
        vec![swf::FillStyle::Color(swf::Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        })]
    );
    assert_eq!(build.shapes[1].styles.line_styles.len(), 1);
    assert_eq!(
        build.shapes[1].styles.line_styles[0].fill_style(),
        &swf::FillStyle::Color(swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        })
    );
}

#[test]
fn pattern_classifies_without_gate() {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{PATTERN_DEFS}<rect x="0" y="0" width="10" height="10" fill="url(#pat)"/></svg>"#
    );
    let s = transcode_svg(svg.as_bytes()).expect("parse");
    assert!(
        !s.gates.iter().any(|g| g.element == "pattern fill"),
        "gates: {:?}",
        s.gates
    );
    assert_eq!(s.shapes.len(), 1);
    assert_eq!(s.shapes[0].mapping, NodeMapping::Shape);
    assert_eq!(s.shapes[0].fill, Some(FillMap::Pattern));
}

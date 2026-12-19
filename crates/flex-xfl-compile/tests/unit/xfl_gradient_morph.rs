#![allow(
    clippy::cast_possible_truncation,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Gradient stop/transform interpolation in morphs
//! (FLEX-64 follow-up 22): equal-kind gradients with equal
//! stop counts blend per Phoenix `blendFillContents` +
//! `blendEntries` + decomposed `blendTransforms` (Auto);
//! None defaults follow gradient lowering. Spread/interp
//! normalized equality, stop-count and kind gates retained.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{
    EdgeSegment, FillKind, FillStyleEntry, GradientEntry, Matrix2d, ShapeEdge, ShapeInterior,
    StrokeStyleEntry,
};

type Pt = (f64, f64);
const SQUARE: [Pt; 4] = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)];
const SQUARE_END: [Pt; 4] = [
    (400.0, 0.0),
    (2400.0, 0.0),
    (2400.0, 2000.0),
    (400.0, 2000.0),
];

fn contour(points: &[Pt]) -> ShapeEdge {
    let mut segments = vec![EdgeSegment::MoveTo(points[0].0, points[0].1)];
    for p in &points[1..] {
        segments.push(EdgeSegment::LineTo(p.0, p.1));
    }
    segments.push(EdgeSegment::LineTo(points[0].0, points[0].1));
    ShapeEdge {
        fill_style_0: 0,
        fill_style_1: 1,
        stroke_style: 0,
        segments,
        edges_raw: None,
        cubics_raw: None,
        decodable: true,
        alternate: false,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn interior(fill: FillKind, points: &[Pt]) -> ShapeInterior {
    ShapeInterior {
        matrix: None,
        fills: vec![FillStyleEntry {
            index: 1,
            fill,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges: vec![contour(points)],
    }
}

fn morpher(start: ShapeInterior, end: ShapeInterior) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![shape_element(start)], 0, Some("shape"));
    start_frame.duration = 4;
    let end_frame = frame_with(vec![shape_element(end)], 4, None);
    symbol_with(
        "GradientMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn shapes_of(symbols: &[flex_xfl::SymbolItem]) -> Vec<swf::Shape> {
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some((**shape).clone()),
            _ => None,
        })
        .collect()
}

fn gradient1(hex: &str) -> FillKind {
    FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix: None,
        entries: vec![stop(hex, 0.0, None)],
    }
}

fn stop(hex: &str, ratio: f64, alpha: Option<f64>) -> GradientEntry {
    GradientEntry {
        color: Some(hex.to_string()),
        ratio: Some(ratio),
        alpha,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn linear(entries: Vec<GradientEntry>, matrix: Option<Matrix2d>) -> FillKind {
    FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix,
        entries,
    }
}

fn record_of(shape: &swf::Shape) -> Option<swf::Gradient> {
    match &shape.styles.fill_styles.first()? {
        swf::FillStyle::LinearGradient(g) | swf::FillStyle::RadialGradient(g) => Some(g.clone()),
        swf::FillStyle::FocalGradient { gradient, .. } => Some(gradient.clone()),
        _ => None,
    }
}

fn find_gradient(shapes: &[swf::Shape], first_ratio: u8) -> swf::Shape {
    shapes
        .iter()
        .find(|s| {
            record_of(s).is_some_and(|g| g.records.first().is_some_and(|r| r.ratio == first_ratio))
        })
        .expect("shape with gradient")
        .clone()
}

#[test]
fn linear_gradient_stops_and_matrix_blend() {
    // p=0.5: stop0 ratio 0->0.5 = 0.25 (byte 64), color
    // #FF0000->#0000FF = (128,0,128); stop1 #FFFFFF->#000000
    // = (128,128,128), alpha 1->0 = 128. Matrix identity ->
    // scale2+tx5px: mid scale 1.5, tx 2.5px = 50 twips.
    let start = linear(
        vec![stop("#FF0000", 0.0, None), stop("#FFFFFF", 1.0, None)],
        None,
    );
    let mut end = linear(
        vec![stop("#0000FF", 0.5, None), stop("#000000", 1.0, Some(0.0))],
        Some(Matrix2d {
            a: 2.0,
            b: 0.0,
            c: 0.0,
            d: 2.0,
            tx: 5.0,
            ty: 0.0,
        }),
    );
    // None spread/interp defaults equal explicit pad/rgb.
    if let FillKind::LinearGradient {
        spread_method,
        interpolation_method,
        ..
    } = &mut end
    {
        *spread_method = Some("pad".to_string());
        *interpolation_method = Some("rgb".to_string());
    }
    let symbols = vec![morpher(
        interior(start, &SQUARE),
        interior(end, &SQUARE_END),
    )];
    let shapes = shapes_of(&symbols);
    let mid = find_gradient(&shapes, 64);
    let g = record_of(&mid).expect("mid gradient");
    assert_eq!(g.records.len(), 2);
    let (r0, r1) = (&g.records[0], &g.records[1]);
    assert_eq!(
        (r0.color.r, r0.color.g, r0.color.b, r0.color.a),
        (128, 0, 128, 255)
    );
    assert_eq!(
        (r1.color.r, r1.color.g, r1.color.b, r1.color.a),
        (128, 128, 128, 128)
    );
    assert_eq!(r1.ratio, 255);
    assert_eq!(g.matrix.a.get(), 98_304);
    assert_eq!(g.matrix.d.get(), 98_304);
    assert_eq!((g.matrix.tx.get(), g.matrix.ty.get()), (50, 0));
}

#[test]
fn radial_focal_and_rotation_matrix_blend() {
    // Focal: None (plain radial) blends as 0.0 -> 0.5: mid
    // focal 0.25 -> Fixed8 byte 64/256. Rotation 0 -> 180deg:
    // mid theta -90deg (the slice-13 angle_delta tie-break
    // wraps +pi to -pi): a=d=0, b=-1, c=1 raw.
    let radial = |focal: Option<f64>, matrix: Option<Matrix2d>, c0: &str, c1: &str| {
        FillKind::RadialGradient {
            spread_method: None,
            interpolation_method: None,
            focal_point_ratio: focal,
            matrix,
            entries: vec![stop(c0, 0.0, None), stop(c1, 1.0, None)],
        }
    };
    let start = radial(None, None, "#FF0000", "#000000");
    let end = radial(
        Some(0.5),
        Some(Matrix2d {
            a: -1.0,
            b: 0.0,
            c: 0.0,
            d: -1.0,
            tx: 0.0,
            ty: 0.0,
        }),
        "#0000FF",
        "#FFFFFF",
    );
    let symbols = vec![morpher(
        interior(start, &SQUARE),
        interior(end, &SQUARE_END),
    )];
    let shapes = shapes_of(&symbols);
    let mid = shapes
        .iter()
        .find(|s| {
            matches!(
                s.styles.fill_styles.first(),
                Some(swf::FillStyle::FocalGradient { .. })
            ) && s
                .styles
                .fill_styles
                .iter()
                .any(|f| matches!(f, swf::FillStyle::FocalGradient { focal_point, .. } if *focal_point == swf::Fixed8::from_f32(0.25)))
        })
        .expect("mid focal shape");
    let g = record_of(mid).expect("mid gradient");
    assert_eq!(
        (
            g.records[0].color.r,
            g.records[0].color.g,
            g.records[0].color.b
        ),
        (128, 0, 128)
    );
    assert_eq!(
        (
            g.records[1].color.r,
            g.records[1].color.g,
            g.records[1].color.b
        ),
        (128, 128, 128)
    );
    assert_eq!(g.matrix.a.get(), 0);
    assert_eq!(g.matrix.b.get(), -65_536);
    assert_eq!(g.matrix.c.get(), 65_536);
    assert_eq!(g.matrix.d.get(), 0);
}

#[test]
fn stroke_gradient_paint_blends() {
    // Stroke paint stops #000000 -> #FFFFFF: mid (128,128,128).
    let grad_paint = |hex: &str| FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix: None,
        entries: vec![stop(hex, 0.0, None), stop(hex, 1.0, None)],
    };
    let mut start = interior(solid("#FF0000"), &SQUARE);
    start.strokes = vec![StrokeStyleEntry {
        index: 1,
        weight: Some(2.0),
        paint: grad_paint("#000000"),
        stroke_raw_attrs: std::collections::BTreeMap::new(),
        raw_attrs: std::collections::BTreeMap::new(),
    }];
    start.edges[0].stroke_style = 1;
    let mut end = interior(solid("#FF0000"), &SQUARE_END);
    end.strokes = vec![StrokeStyleEntry {
        index: 1,
        weight: Some(2.0),
        paint: grad_paint("#FFFFFF"),
        stroke_raw_attrs: std::collections::BTreeMap::new(),
        raw_attrs: std::collections::BTreeMap::new(),
    }];
    end.edges[0].stroke_style = 1;
    let symbols = vec![morpher(start, end)];
    let shapes = shapes_of(&symbols);
    let mid = shapes
        .iter()
        .find(|s| {
            matches!(
                s.styles.line_styles.first().map(swf::LineStyle::fill_style),
                Some(swf::FillStyle::LinearGradient(g))
                    if g.records.first().is_some_and(|r| r.color.r == 128)
            )
        })
        .expect("mid shape with blended stroke gradient");
    assert_eq!(mid.styles.line_styles[0].width().get(), 40);
}

#[test]
fn gradient_morph_retained_gates() {
    // Stop-count mismatch gates.
    let count_mismatch = morpher(
        interior(linear(vec![stop("#FF0000", 0.0, None)], None), &SQUARE),
        interior(
            linear(
                vec![stop("#FF0000", 0.0, None), stop("#0000FF", 1.0, None)],
                None,
            ),
            &SQUARE_END,
        ),
    );
    // Linear <-> radial kind mismatch gates.
    let kind_mismatch = morpher(
        interior(gradient1("#FF0000"), &SQUARE),
        interior(
            FillKind::RadialGradient {
                spread_method: None,
                interpolation_method: None,
                focal_point_ratio: None,
                matrix: None,
                entries: vec![stop("#FF0000", 0.0, None)],
            },
            &SQUARE_END,
        ),
    );
    // Spread mismatch (normalized None=pad vs reflect) gates.
    let mut reflected = linear(vec![stop("#0000FF", 0.0, None)], None);
    if let FillKind::LinearGradient { spread_method, .. } = &mut reflected {
        *spread_method = Some("reflect".to_string());
    }
    let spread_mismatch = morpher(
        interior(linear(vec![stop("#FF0000", 0.0, None)], None), &SQUARE),
        interior(reflected, &SQUARE_END),
    );
    // Singular gradient matrix (zero scale) gates.
    let singular = morpher(
        interior(linear(vec![stop("#FF0000", 0.0, None)], None), &SQUARE),
        interior(
            linear(
                vec![stop("#0000FF", 0.0, None)],
                Some(Matrix2d {
                    a: 0.0,
                    b: 0.0,
                    c: 0.0,
                    d: 0.0,
                    tx: 0.0,
                    ty: 0.0,
                }),
            ),
            &SQUARE_END,
        ),
    );
    for symbol in [count_mismatch, kind_mismatch, spread_mismatch, singular] {
        let symbols = vec![symbol];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

#[test]
fn skewed_gradient_matrix_blends() {
    // Start identity gradient matrix; end skewed (a=1,b=1,
    // c=0,d=1): Phoenix parts sx=sqrt(2), skewY=pi/4, sy=1,
    // skewX=0. Mid: sx=(1+sqrt(2))/2, sy=1, skewX=0,
    // skewY=pi/8. Recompose: a=sx*cos(pi/8), b=sx*sin(pi/8),
    // c=0, d=1. (Slice-22 deviation test, now landed.)
    let symbols = vec![morpher(
        interior(linear(vec![stop("#FF0000", 0.0, None)], None), &SQUARE),
        interior(
            linear(
                vec![stop("#0000FF", 0.0, None)],
                Some(Matrix2d {
                    a: 1.0,
                    b: 1.0,
                    c: 0.0,
                    d: 1.0,
                    tx: 0.0,
                    ty: 0.0,
                }),
            ),
            &SQUARE_END,
        ),
    )];
    let shapes = shapes_of(&symbols);
    let sx = f64::midpoint(1.0, std::f64::consts::SQRT_2);
    let want_a = sx * std::f64::consts::FRAC_PI_8.cos();
    let want_b = sx * std::f64::consts::FRAC_PI_8.sin();
    let mid = shapes
        .iter()
        .find(|s| {
            record_of(s).is_some_and(|g| (f64::from(g.matrix.a.to_f32()) - want_a).abs() < 0.002)
        })
        .expect("mid shape with blended skewed gradient matrix");
    let g = record_of(mid).expect("mid gradient");
    assert!(
        (f64::from(g.matrix.b.to_f32()) - want_b).abs() < 0.002,
        "b={} want {want_b}",
        g.matrix.b.to_f32()
    );
    assert!(g.matrix.c.to_f32().abs() < 0.002);
    assert!((f64::from(g.matrix.d.to_f32()) - 1.0).abs() < 0.002);
}

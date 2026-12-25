//! Gradient stop/transform interpolation in morphs:
//! equal-kind gradients with equal stop counts travel as
//! start/end style pairs in the emitted DefineMorphShape (the
//! player blends stops and matrices per ratio); mixed
//! radial/focal pairs promote the radial side to focal 0.
//! Spread/interp normalized equality, stop-count and kind
//! gates retained.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use super::xfl_morph_support::{placed_morph_ratios, single_morph};
use ash_xfl::{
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

fn morpher(start: ShapeInterior, end: ShapeInterior) -> ash_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![shape_element(start)], 0, Some("shape"));
    start_frame.duration = 4;
    let end_frame = frame_with(vec![shape_element(end)], 4, None);
    symbol_with(
        "GradientMorpher",
        timeline_with(vec![layer_with(
            "Art",
            ash_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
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

#[test]
fn linear_gradient_stops_and_matrix_blend() {
    // Player interpolates stop ratios/colors and gradient matrix
    // between the morph's start/end style tables at each ratio.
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    let swf::FillStyle::LinearGradient(start_g) = &morph.start.fill_styles[0] else {
        panic!("start linear gradient expected");
    };
    let swf::FillStyle::LinearGradient(end_g) = &morph.end.fill_styles[0] else {
        panic!("end linear gradient expected");
    };
    assert_eq!(start_g.records.len(), 2);
    assert_eq!(
        (
            start_g.records[0].ratio,
            start_g.records[0].color.r,
            start_g.records[0].color.a
        ),
        (0, 255, 255)
    );
    assert_eq!(
        (
            end_g.records[0].ratio,
            end_g.records[0].color.b,
            end_g.records[0].color.a
        ),
        (128, 255, 255)
    );
    assert_eq!((end_g.records[1].color.r, end_g.records[1].color.a), (0, 0));
    assert_eq!(
        (end_g.matrix.a.get(), end_g.matrix.d.get()),
        (131_072, 131_072)
    );
    assert_eq!((end_g.matrix.tx.get(), end_g.matrix.ty.get()), (100, 0));
    assert_eq!(
        placed_morph_ratios(&lowerer),
        vec![0, 16384, 32768, 49151, 65535]
    );
}

#[test]
fn radial_focal_and_rotation_matrix_blend() {
    // Mixed radial/focal pair promotes the radial side to focal 0
    // (one SWF morph fill variant); end matrix is the authored
    // 180-degree rotation, start identity.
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert_eq!(
        morph.version, 2,
        "focal gradient requires DefineMorphShape2"
    );
    let swf::FillStyle::FocalGradient {
        gradient: start_g,
        focal_point: start_focal,
    } = &morph.start.fill_styles[0]
    else {
        panic!("promoted start focal gradient expected");
    };
    let swf::FillStyle::FocalGradient {
        gradient: end_g,
        focal_point: end_focal,
    } = &morph.end.fill_styles[0]
    else {
        panic!("end focal gradient expected");
    };
    assert_eq!(*start_focal, swf::Fixed8::from_f32(0.0));
    assert_eq!(*end_focal, swf::Fixed8::from_f32(128.0 / 256.0));
    assert_eq!(
        (start_g.records[0].color.r, start_g.records[0].color.b),
        (255, 0)
    );
    assert_eq!(
        (end_g.records[0].color.r, end_g.records[0].color.b),
        (0, 255)
    );
    assert_eq!((end_g.matrix.a.get(), end_g.matrix.b.get()), (-65_536, 0));
    assert_eq!((end_g.matrix.c.get(), end_g.matrix.d.get()), (0, -65_536));
}

#[test]
fn stroke_gradient_paint_blends() {
    // Stroke paint stops #000000 -> #FFFFFF travel in the
    // complex line style pair (DefineMorphShape2).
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert_eq!(morph.version, 2, "complex line style requires v2");
    assert_eq!(morph.start.line_styles[0].width().get(), 40);
    let swf::FillStyle::LinearGradient(start_g) = morph.start.line_styles[0].fill_style() else {
        panic!("start stroke gradient expected");
    };
    let swf::FillStyle::LinearGradient(end_g) = morph.end.line_styles[0].fill_style() else {
        panic!("end stroke gradient expected");
    };
    assert_eq!(start_g.records[0].color.r, 0);
    assert_eq!(end_g.records[0].color.r, 255);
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
        let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

#[test]
fn skewed_gradient_matrix_blends() {
    // Start identity gradient matrix; end skewed (a=1,b=1,
    // c=0,d=1) travels in the morph end style table; the
    // player blends the matrix per ratio.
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    let swf::FillStyle::LinearGradient(start_g) = &morph.start.fill_styles[0] else {
        panic!("start linear gradient expected");
    };
    let swf::FillStyle::LinearGradient(end_g) = &morph.end.fill_styles[0] else {
        panic!("end linear gradient expected");
    };
    assert_eq!(
        (start_g.matrix.a.get(), start_g.matrix.b.get()),
        (65_536, 0)
    );
    assert_eq!(
        (end_g.matrix.a.get(), end_g.matrix.b.get()),
        (65_536, 65_536)
    );
    assert_eq!((end_g.matrix.c.get(), end_g.matrix.d.get()), (0, 65_536));
    assert_eq!(
        placed_morph_ratios(&lowerer),
        vec![0, 16384, 32768, 49151, 65535]
    );
}

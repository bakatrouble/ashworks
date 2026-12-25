//! Style interpolation in morphs:
//! compatible start/end style tables travel in the emitted
//! DefineMorphShape (solid/gradient/line width pairs), so the
//! player lerps them per ratio; incompatible style changes
//! gate or fall back to per-frame baking. Gradients require
//! equal-kind/equal-stop compatibility, bitmap/unknown paints
//! require exact equality, fill-count and stroke-attr changes
//! gate.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use super::xfl_morph_support::{placed_morph_ratios, single_morph};
use ash_xfl::{
    EdgeSegment, FillKind, FillStyleEntry, GradientEntry, MorphHint, ShapeEdge, ShapeInterior,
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

fn contour(points: &[Pt], stroke: u16) -> ShapeEdge {
    let mut segments = vec![EdgeSegment::MoveTo(points[0].0, points[0].1)];
    for p in &points[1..] {
        segments.push(EdgeSegment::LineTo(p.0, p.1));
    }
    segments.push(EdgeSegment::LineTo(points[0].0, points[0].1));
    ShapeEdge {
        fill_style_0: 0,
        fill_style_1: 1,
        stroke_style: stroke,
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
        edges: vec![contour(points, 0)],
    }
}

fn stroke_entry(weight: f64, hex: &str) -> StrokeStyleEntry {
    StrokeStyleEntry {
        index: 1,
        weight: Some(weight),
        paint: solid(hex),
        stroke_raw_attrs: std::collections::BTreeMap::new(),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn morpher(start: ShapeInterior, end: ShapeInterior, hints: Vec<MorphHint>) -> ash_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![shape_element(start)], 0, Some("shape"));
    start_frame.duration = 4;
    start_frame.has_morph_hints = !hints.is_empty();
    start_frame.morph_hints = hints;
    let end_frame = frame_with(vec![shape_element(end)], 4, None);
    symbol_with(
        "StyleMorpher",
        timeline_with(vec![layer_with(
            "Art",
            ash_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

#[test]
fn restyled_solid_fill_morph_lerps_color_identical_structure() {
    // Player lerps #FF0000 -> #0000FF across the ratio
    // sequence (Phoenix mixByte at p=0.5 rounds to 128,0,128);
    // the morph tag carries the endpoint style tables and the
    // linear per-frame ratio placement.
    let symbols = vec![morpher(
        interior(solid("#FF0000"), &SQUARE),
        interior(solid("#0000FF"), &SQUARE_END),
        vec![],
    )];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert_eq!(
        morph.start.fill_styles.first().map(|f| match f {
            swf::FillStyle::Color(c) => (c.r, c.g, c.b, c.a),
            other => panic!("unexpected start fill {other:?}"),
        }),
        Some((255, 0, 0, 255))
    );
    assert_eq!(
        morph.end.fill_styles.first().map(|f| match f {
            swf::FillStyle::Color(c) => (c.r, c.g, c.b, c.a),
            other => panic!("unexpected end fill {other:?}"),
        }),
        Some((0, 0, 255, 255))
    );
    assert_eq!(
        placed_morph_ratios(&lowerer),
        vec![0, 16384, 32768, 49151, 65535]
    );
}

#[test]
fn restyled_solid_fill_morph_lerps_alpha_and_color() {
    // Alpha: None (=1.0) -> 0.0 endpoints in the morph styles.
    let end_fill = FillKind::Solid {
        color: Some("#0000FF".to_string()),
        alpha: Some(0.0),
    };
    let symbols = vec![morpher(
        interior(solid("#FF0000"), &SQUARE),
        interior(end_fill, &SQUARE_END),
        vec![],
    )];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert!(matches!(
        &morph.start.fill_styles[0],
        swf::FillStyle::Color(c) if c.a == 255
    ));
    assert!(matches!(
        &morph.end.fill_styles[0],
        swf::FillStyle::Color(c) if c.a == 0
    ));
}

#[test]
fn restyled_solid_morph_lerps_in_hinted_and_automatic_paths() {
    let hint = MorphHint {
        start_point: Some((2000.0, 0.0)),
        end_point: Some((2400.0, 0.0)),
        key: "a".to_string(),
        raw_attrs: std::collections::BTreeMap::new(),
    };
    // Hinted: identical structure with one corner hint.
    let hinted = morpher(
        interior(solid("#FF0000"), &SQUARE),
        interior(solid("#00FF00"), &SQUARE_END),
        vec![hint],
    );
    let symbols = vec![hinted];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert!(matches!(
        &morph.start.fill_styles[0],
        swf::FillStyle::Color(c) if (c.r, c.g, c.b) == (255, 0, 0)
    ));
    assert!(matches!(
        &morph.end.fill_styles[0],
        swf::FillStyle::Color(c) if (c.r, c.g, c.b) == (0, 255, 0)
    ));
    // Automatic: differing vertex counts (split top edge).
    let split_end = [
        (400.0, 0.0),
        (1400.0, 0.0),
        (2400.0, 0.0),
        (2400.0, 2000.0),
        (400.0, 2000.0),
    ];
    let automatic = morpher(
        interior(solid("#FF0000"), &SQUARE),
        interior(solid("#0000FF"), &split_end),
        vec![],
    );
    let symbols = vec![automatic];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert_eq!(
        morph.start.fill_styles.len(),
        1,
        "resampled morph keeps one fill style"
    );
    assert!(matches!(
        &morph.end.fill_styles[0],
        swf::FillStyle::Color(c) if (c.r, c.g, c.b) == (0, 0, 255)
    ));
}

#[test]
fn stroke_paint_and_weight_lerp_with_fill() {
    // Stroke: weight 2 -> 4 (40 -> 80 twips), paint
    // #000000 -> #FFFFFF, fill stays red.
    let mut start = interior(solid("#FF0000"), &SQUARE);
    start.strokes = vec![stroke_entry(2.0, "#000000")];
    start.edges[0].stroke_style = 1;
    let mut end = interior(solid("#FF0000"), &SQUARE_END);
    end.strokes = vec![stroke_entry(4.0, "#FFFFFF")];
    end.edges[0].stroke_style = 1;
    let symbols = vec![morpher(start, end, vec![])];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert_eq!(morph.start.line_styles[0].width().get(), 40);
    assert_eq!(morph.end.line_styles[0].width().get(), 80);
    match morph.start.line_styles[0].fill_style() {
        swf::FillStyle::Color(c) => assert_eq!((c.r, c.g, c.b), (0, 0, 0)),
        other => panic!("expected solid stroke paint, got {other:?}"),
    }
    match morph.end.line_styles[0].fill_style() {
        swf::FillStyle::Color(c) => assert_eq!((c.r, c.g, c.b), (255, 255, 255)),
        other => panic!("expected solid stroke paint, got {other:?}"),
    }
}

fn gradient(hex: &str) -> FillKind {
    FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix: None,
        entries: vec![GradientEntry {
            color: Some(hex.to_string()),
            ratio: Some(0.0),
            alpha: None,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

#[test]
fn style_morph_retained_gates() {
    // Fill-count mismatch gates.
    let mut two_fills = interior(solid("#FF0000"), &SQUARE_END);
    two_fills.fills.push(FillStyleEntry {
        index: 2,
        fill: solid("#00FF00"),
        raw_attrs: std::collections::BTreeMap::new(),
    });
    let count_mismatch = morpher(interior(solid("#FF0000"), &SQUARE), two_fills, vec![]);
    // Kind mismatch (solid -> gradient) gates.
    let kind_mismatch = morpher(
        interior(solid("#FF0000"), &SQUARE),
        interior(gradient("#FF0000"), &SQUARE_END),
        vec![],
    );
    // Differing gradient stops morph with blended entries
    // (see `linear_gradient_stops_and_matrix_blend`) — not gated.
    // Differing unknown (bitmap) paint gates.
    let bitmap_mismatch = morpher(
        interior(FillKind::Unknown("BitmapFill".to_string()), &SQUARE),
        interior(FillKind::Unknown("OtherFill".to_string()), &SQUARE_END),
        vec![],
    );
    // Stroke attrs (caps etc.) differing gates.
    let mut caps_start = interior(solid("#FF0000"), &SQUARE);
    caps_start.strokes = vec![stroke_entry(2.0, "#000000")];
    caps_start.edges[0].stroke_style = 1;
    let mut caps_end = interior(solid("#FF0000"), &SQUARE_END);
    let mut caps = stroke_entry(2.0, "#000000");
    caps.stroke_raw_attrs
        .insert("caps".to_string(), "round".to_string());
    caps_end.strokes = vec![caps];
    caps_end.edges[0].stroke_style = 1;
    let caps_mismatch = morpher(caps_start, caps_end, vec![]);
    for symbol in [
        count_mismatch,
        kind_mismatch,
        bitmap_mismatch,
        caps_mismatch,
    ] {
        let symbols = vec![symbol];
        let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

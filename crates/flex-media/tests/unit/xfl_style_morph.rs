#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Style interpolation in morphs (FLEX-64 follow-up 21):
//! emission is per-frame synthetic shapes (styles cloned
//! from the start keyframe today), so differing SOLID fill /
//! stroke-paint colors and stroke weights lerp at synthetic
//! element construction (Phoenix `morphedShape`/`blendFills`/
//! `blendStrokes`, shape_tween.cpp:61-152: first keyframe's
//! table by index, per-channel byte mix rounded). Gradients
//! require exact equality, bitmap/unknown paints require
//! exact equality, fill-count and stroke-attr changes gate.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{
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

fn morpher(
    start: ShapeInterior,
    end: ShapeInterior,
    hints: Vec<MorphHint>,
) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![shape_element(start)], 0, Some("shape"));
    start_frame.duration = 4;
    start_frame.has_morph_hints = !hints.is_empty();
    start_frame.morph_hints = hints;
    let end_frame = frame_with(vec![shape_element(end)], 4, None);
    symbol_with(
        "StyleMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn shapes_of(symbols: &[flex_xfl::SymbolItem]) -> Vec<swf::Shape> {
    let mut lowerer = flex_media::Lowerer::new(symbols);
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

fn solid_at(shape: &swf::Shape, slot: usize) -> Option<(u8, u8, u8, u8)> {
    match shape.styles.fill_styles.get(slot) {
        Some(swf::FillStyle::Color(c)) => Some((c.r, c.g, c.b, c.a)),
        _ => None,
    }
}

fn find_fill(shapes: &[swf::Shape], want: (u8, u8, u8, u8)) -> Option<swf::Shape> {
    shapes
        .iter()
        .find(|s| solid_at(s, 0) == Some(want))
        .cloned()
}

#[test]
fn restyled_solid_fill_morph_lerps_color_identical_structure() {
    // Mid frame (p=0.5): #FF0000 -> #0000FF lerps per channel
    // with rounding (Phoenix mixByte): (128,0,128).
    let symbols = vec![morpher(
        interior(solid("#FF0000"), &SQUARE),
        interior(solid("#0000FF"), &SQUARE_END),
        vec![],
    )];
    let shapes = shapes_of(&symbols);
    let mid = find_fill(&shapes, (128, 0, 128, 255)).expect("mid shape with lerped fill");
    assert_eq!(
        (
            mid.shape_bounds.x_min.get(),
            mid.shape_bounds.y_min.get(),
            mid.shape_bounds.x_max.get(),
            mid.shape_bounds.y_max.get()
        ),
        (200, 0, 2200, 2000)
    );
    assert!(find_fill(&shapes, (255, 0, 0, 255)).is_some());
    assert!(find_fill(&shapes, (0, 0, 255, 255)).is_some());
}

#[test]
fn restyled_solid_fill_morph_lerps_alpha_and_color() {
    // Alpha: None (=1.0) -> 0.0 lerps to 256-step 128 at p=0.5.
    let end_fill = FillKind::Solid {
        color: Some("#0000FF".to_string()),
        alpha: Some(0.0),
    };
    let symbols = vec![morpher(
        interior(solid("#FF0000"), &SQUARE),
        interior(end_fill, &SQUARE_END),
        vec![],
    )];
    let shapes = shapes_of(&symbols);
    assert!(
        find_fill(&shapes, (128, 0, 128, 128)).is_some(),
        "alpha lerped"
    );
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
    let shapes = shapes_of(&[hinted]);
    assert!(
        find_fill(&shapes, (128, 128, 0, 255)).is_some(),
        "hinted mid fill lerped"
    );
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
    let shapes = shapes_of(&[automatic]);
    assert!(
        find_fill(&shapes, (128, 0, 128, 255)).is_some(),
        "automatic mid fill lerped"
    );
}

#[test]
fn stroke_paint_and_weight_lerp_with_fill() {
    // Stroke: weight 2 -> 4 (mid 3pt = 60 twips), paint
    // #000000 -> #FFFFFF (mid 128,128,128). Fill stays red.
    let mut start = interior(solid("#FF0000"), &SQUARE);
    start.strokes = vec![stroke_entry(2.0, "#000000")];
    start.edges[0].stroke_style = 1;
    let mut end = interior(solid("#FF0000"), &SQUARE_END);
    end.strokes = vec![stroke_entry(4.0, "#FFFFFF")];
    end.edges[0].stroke_style = 1;
    let symbols = vec![morpher(start, end, vec![])];
    let shapes = shapes_of(&symbols);
    let mid = shapes
        .iter()
        .find(|s| {
            s.styles
                .line_styles
                .first()
                .is_some_and(|l| l.width().get() == 60)
        })
        .expect("mid shape with lerped stroke width");
    match mid.styles.line_styles[0].fill_style() {
        swf::FillStyle::Color(c) => assert_eq!((c.r, c.g, c.b), (128, 128, 128)),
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
    // Differing gradient stops gate (gradients require equality).
    let gradient_mismatch = morpher(
        interior(gradient("#FF0000"), &SQUARE),
        interior(gradient("#0000FF"), &SQUARE_END),
        vec![],
    );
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
        gradient_mismatch,
        bitmap_mismatch,
        caps_mismatch,
    ] {
        let symbols = vec![symbol];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

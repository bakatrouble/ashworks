#![allow(
    clippy::cast_possible_truncation,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Hinted shape-tween tests (FLEX-64 follow-up 15): hints pin
//! arc-length fraction knots (Phoenix `pairSegment` rule);
//! outlines resample at the union of both sides' anchors plus
//! knots per hint span, then lerp paired parts. Expected
//! mid-frame points below are hand-derived from that rule.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{EdgeSegment, FillStyleEntry, MorphHint, ShapeEdge, ShapeInterior};

type Pt = (f64, f64);

fn outline_interior(points: &[Pt]) -> ShapeInterior {
    let mut segments = vec![EdgeSegment::MoveTo(points[0].0, points[0].1)];
    for p in &points[1..] {
        segments.push(EdgeSegment::LineTo(p.0, p.1));
    }
    segments.push(EdgeSegment::LineTo(points[0].0, points[0].1));
    ShapeInterior {
        matrix: None,
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#FF0000"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges: vec![ShapeEdge {
            fill_style_0: 0,
            fill_style_1: 1,
            stroke_style: 0,
            segments,
            edges_raw: None,
            cubics_raw: None,
            decodable: true,
            alternate: false,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

// Start: 2000x2000 square. End: same square shifted +400x with
// an extra vertex splitting the bottom edge (5 segments).
const START: [Pt; 4] = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)];
const END: [Pt; 5] = [
    (400.0, 0.0),
    (1400.0, 0.0),
    (2400.0, 0.0),
    (2400.0, 2000.0),
    (400.0, 2000.0),
];

fn hint(key: &str, start: Pt, end: Pt) -> MorphHint {
    MorphHint {
        start_point: Some(start),
        end_point: Some(end),
        key: key.to_string(),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn hinted_morpher(hints: Vec<MorphHint>) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(
        vec![shape_element(outline_interior(&START))],
        0,
        Some("shape"),
    );
    start_frame.duration = 4;
    start_frame.has_morph_hints = true;
    start_frame.morph_hints = hints;
    let end_frame = frame_with(vec![shape_element(outline_interior(&END))], 4, None);
    symbol_with(
        "HintMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn corner_hints() -> Vec<MorphHint> {
    vec![
        hint("a", (2000.0, 0.0), (2400.0, 0.0)),
        hint("b", (0.0, 2000.0), (400.0, 2000.0)),
    ]
}

fn shape_bounds(lowerer: &flex_media::Lowerer<'_>) -> Vec<swf::Rectangle<swf::Twips>> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.shape_bounds),
            _ => None,
        })
        .collect()
}

#[test]
fn hinted_morph_resamples_differing_structures() {
    // Fractions (perimeters both 8000): hint a at 0.25 on both
    // outlines (offsets), b rebased at 0.5 on both. Union of
    // rebased anchors {0,.25,.5,.75,.875} resamples the bottom
    // edge of the start (one 2000 segment) and the end's two
    // 1000 segments into paired parts:
    //   a(2000,0)->(2400,0) ... (200,0)->(1200,0) at p=0.5.
    // Full mid-frame outline (hand-derived pairs, p=0.5):
    //   (2200,0) (2200,2000) (200,2000) (200,0) (1200,0) close.
    let symbols = vec![hinted_morpher(corner_hints())];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    assert_eq!(bounds.len(), 5, "one baked shape per frame incl. keys");
    let mid = &bounds[2];
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (200, 0, 2200, 2000),
        "mid-frame hinted bounds"
    );
    let shapes: Vec<&swf::Shape> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(shapes[2].shape.len(), 6, "style change + 5 resampled edges");
}

#[test]
fn mismatched_and_off_outline_hints_gate() {
    let cases = [
        // Hint far from the start outline: not snapped, gates.
        vec![hint("a", (9999.0, 9999.0), (2400.0, 0.0))],
        // End order a,c,b against start order a,b,c: cyclic
        // order folds, knots not monotone on the end outline.
        vec![
            hint("a", (2000.0, 0.0), (2400.0, 0.0)),
            hint("b", (2000.0, 2000.0), (400.0, 2000.0)),
            hint("c", (0.0, 2000.0), (2400.0, 2000.0)),
        ],
        // Missing end point.
        vec![MorphHint {
            start_point: Some((2000.0, 0.0)),
            end_point: None,
            key: "a".to_string(),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    ];
    for hints in cases {
        let symbols = vec![hinted_morpher(hints)];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
    // Untouched differing structures still gate (slice 13 rule).
    let mut unhinted = hinted_morpher(vec![]);
    let frame = &mut unhinted.timeline.as_mut().unwrap().layers[0].frames[0];
    frame.has_morph_hints = false;
    let symbols = vec![unhinted];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

// --- Multi-contour hinted morphs (follow-up 16) ---

fn contour_edge(points: &[Pt], fill0: u16, fill1: u16) -> ShapeEdge {
    let mut segments = vec![EdgeSegment::MoveTo(points[0].0, points[0].1)];
    for p in &points[1..] {
        segments.push(EdgeSegment::LineTo(p.0, p.1));
    }
    segments.push(EdgeSegment::LineTo(points[0].0, points[0].1));
    ShapeEdge {
        fill_style_0: fill0,
        fill_style_1: fill1,
        stroke_style: 0,
        segments,
        edges_raw: None,
        cubics_raw: None,
        decodable: true,
        alternate: false,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn multi_interior(outer: &[Pt], inner: &[Pt]) -> ShapeInterior {
    ShapeInterior {
        matrix: None,
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#FF0000"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges: vec![contour_edge(outer, 0, 1), contour_edge(inner, 1, 0)],
    }
}

const OUTER_START: [Pt; 4] = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)];
const OUTER_END: [Pt; 4] = [
    (400.0, 0.0),
    (2400.0, 0.0),
    (2400.0, 2000.0),
    (400.0, 2000.0),
];
const INNER_START: [Pt; 4] = [
    (600.0, 600.0),
    (1400.0, 600.0),
    (1400.0, 1400.0),
    (600.0, 1400.0),
];
// Inner end splits its top edge with an extra vertex (5 points).
const INNER_END: [Pt; 5] = [
    (1000.0, 600.0),
    (1600.0, 600.0),
    (2200.0, 600.0),
    (2200.0, 1400.0),
    (1000.0, 1400.0),
];

fn multi_morpher(
    start: ShapeInterior,
    end: ShapeInterior,
    hints: Vec<MorphHint>,
) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![shape_element(start)], 0, Some("shape"));
    start_frame.duration = 4;
    start_frame.has_morph_hints = true;
    start_frame.morph_hints = hints;
    let end_frame = frame_with(vec![shape_element(end)], 4, None);
    symbol_with(
        "MultiMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn multi_hints() -> Vec<MorphHint> {
    vec![
        hint("a", (2000.0, 0.0), (2400.0, 0.0)),
        hint("b", (1400.0, 600.0), (2200.0, 600.0)),
    ]
}

/// Absolute anchor points of one lowered shape (record walk).
fn anchors_of(shape: &swf::Shape) -> Vec<(i32, i32)> {
    let mut points = Vec::new();
    let mut pen = (0i32, 0i32);
    for record in &shape.shape {
        match record {
            swf::ShapeRecord::StyleChange(change) => {
                if let Some(mv) = change.move_to {
                    pen = (mv.x.get(), mv.y.get());
                    points.push(pen);
                }
            }
            swf::ShapeRecord::StraightEdge { delta } => {
                pen = (pen.0 + delta.dx.get(), pen.1 + delta.dy.get());
                points.push(pen);
            }
            swf::ShapeRecord::CurvedEdge {
                control_delta,
                anchor_delta,
            } => {
                pen = (
                    pen.0 + control_delta.dx.get() + anchor_delta.dx.get(),
                    pen.1 + control_delta.dy.get() + anchor_delta.dy.get(),
                );
                points.push(pen);
            }
        }
    }
    points
}

#[test]
fn multi_contour_hinted_morph_pairs_bijectively() {
    let symbols = vec![multi_morpher(
        multi_interior(&OUTER_START, &INNER_START),
        multi_interior(&OUTER_END, &INNER_END),
        multi_hints(),
    )];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    assert_eq!(bounds.len(), 5);
    let mid = &bounds[2];
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (200, 0, 2200, 2000),
        "outer contour midpoint bounds"
    );
    let shapes: Vec<&swf::Shape> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.as_ref()),
            _ => None,
        })
        .collect();
    let anchors = anchors_of(shapes[2]);
    // Inner contour lerps at p=0.5 (hand-derived by fraction,
    // perimeters 3200 vs 4000, knot fractions .25/.30):
    // knot (1400,600)->(2200,600) = (1800,600); start corner
    // (1400,1400) at rebased .25 pairs end fraction .55 =
    // (2000,1400), giving (1700,1400); left-top corner
    // (600,1400)->(1000,1400) = (800,1400) (equal fractions);
    // left-bottom pairs by fraction (600,600) at rebased 0.75
    // with end fraction 0.05 = (1200,600), giving (900,600).
    for expected in [(900, 600), (1800, 600), (1700, 1400), (800, 1400)] {
        assert!(
            anchors.contains(&expected),
            "inner anchor {expected:?} present"
        );
    }
    let moves = shapes[2]
        .shape
        .iter()
        .filter(|r| matches!(r, swf::ShapeRecord::StyleChange(c) if c.move_to.is_some()))
        .count();
    assert_eq!(moves, 2, "both contours present in the mid shape");
}

#[test]
fn multi_contour_unpaired_mismatched_and_conflicted_gate() {
    let start = || multi_interior(&OUTER_START, &INNER_START);
    let end = || multi_interior(&OUTER_END, &INNER_END);
    // Inner contour has no hint: coverage fails, gates.
    let outer_only = multi_morpher(
        start(),
        end(),
        vec![hint("a", (2000.0, 0.0), (2400.0, 0.0))],
    );
    // Contour-count mismatch: end gains a third contour.
    let mut end3 = end();
    end3.edges.push(contour_edge(
        &[(900.0, 900.0), (1100.0, 900.0), (1100.0, 1100.0)],
        0,
        1,
    ));
    let mismatched = multi_morpher(start(), end3, multi_hints());
    // Start outer contour linked to two different end contours.
    let conflicted = multi_morpher(
        start(),
        end(),
        vec![
            hint("a", (2000.0, 0.0), (2400.0, 0.0)),
            hint("b", (1400.0, 600.0), (2200.0, 600.0)),
            hint("c", (0.0, 0.0), (1000.0, 600.0)),
        ],
    );
    for symbol in [outer_only, mismatched, conflicted] {
        let symbols = vec![symbol];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

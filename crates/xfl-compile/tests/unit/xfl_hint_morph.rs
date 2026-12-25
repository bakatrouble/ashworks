//! Hinted shape-tween tests: hints pin
//! arc-length fraction knots (Phoenix `pairSegment` rule);
//! outlines resample at the union of both sides' anchors plus
//! knots per hint span, then lerp paired parts. Expected
//! mid-frame points below are hand-derived from that rule.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use super::xfl_morph_support::{morph_bounds_at, placed_morph_ratios, single_morph};
use ash_xfl::{EdgeSegment, FillStyleEntry, MorphHint, ShapeEdge, ShapeInterior};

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

fn hinted_morpher(hints: Vec<MorphHint>) -> ash_xfl::SymbolItem {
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
            ash_xfl::LayerType::Normal,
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
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let morph = single_morph(&lowerer);
    assert_eq!(
        morph_bounds_at(&morph, 0.5),
        (200, 0, 2200, 2000),
        "mid-frame hinted bounds"
    );
    assert_eq!(
        morph.start.shape.len(),
        6,
        "style change + 5 resampled edges (start)"
    );
    assert_eq!(
        morph.end.shape.len(),
        6,
        "style change + 5 resampled edges (end)"
    );
    assert_eq!(
        placed_morph_ratios(&lowerer),
        vec![0, 16384, 32768, 49151, 65535]
    );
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
        let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
    // Differing structures without hints morph via automatic
    // pairing (see `xfl_auto_morph`).
}

#[test]
fn folded_vertex_hint_snaps_to_vertex_not_neighbor_branch() {
    // Boundary case: authored hints sit exactly on
    // outline vertices (FFDec emits curve-start points,
    // MorphShapeTween.java:365). The end outline folds back
    // in a 2-twip-wide hairpin, so the folded vertex
    // (2, 500) lies 2 twips from the opposite branch while
    // arc-length sampling (spacing ~117 twips over the
    // 30000-twip perimeter) lands nearer samples on that
    // branch and hill-climbing converges there — snapped
    // fraction ~0.017 instead of ~0.65, folding the knot
    // sequence. Vertex-first snap (exact piece-start
    // anchors win when no farther than the continuous
    // candidate) keeps the authored correspondence.
    fn hairpin(inner_x: f64) -> ShapeInterior {
        outline_interior(&[
            (0.0, 0.0),
            (0.0, 10000.0),
            (inner_x, 10000.0),
            (inner_x, 500.0),
            (5000.0, 500.0),
            (5000.0, 0.0),
        ])
    }
    let mut start_frame = frame_with(vec![shape_element(hairpin(200.0))], 0, Some("shape"));
    start_frame.duration = 4;
    start_frame.has_morph_hints = true;
    start_frame.morph_hints = vec![
        hint("a", (0.0, 0.0), (0.0, 0.0)),
        hint("b", (0.0, 10000.0), (0.0, 10000.0)),
        hint("c", (200.0, 500.0), (2.0, 500.0)),
        hint("d", (5000.0, 0.0), (5000.0, 0.0)),
    ];
    let end_frame = frame_with(vec![shape_element(hairpin(2.0))], 4, None);
    let symbols = vec![symbol_with(
        "FoldMorpher",
        timeline_with(vec![layer_with(
            "Art",
            ash_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "folded vertex hint lowers (vertex-first snap)"
    );
    let morph = single_morph(&lowerer);
    assert_eq!(
        morph.start.shape.len(),
        morph.end.shape.len(),
        "paired resampled records"
    );
    assert_eq!(placed_morph_ratios(&lowerer).len(), 5);
}

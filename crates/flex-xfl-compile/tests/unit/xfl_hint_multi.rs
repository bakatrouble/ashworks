#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Multi-contour hinted-morph tests (FLEX-64 follow-ups 16-17):
//! bijective hint pairing, Phoenix leftover pairing by
//! fill/winding groups, and grow/shrink-from-middle extras.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{EdgeSegment, FillStyleEntry, MorphHint, ShapeEdge, ShapeInterior};

type Pt = (f64, f64);

fn hint(key: &str, start: Pt, end: Pt) -> MorphHint {
    MorphHint {
        start_point: Some(start),
        end_point: Some(end),
        key: key.to_string(),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn shape_bounds(lowerer: &flex_xfl_compile::Lowerer<'_>) -> Vec<swf::Rectangle<swf::Twips>> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.shape_bounds),
            _ => None,
        })
        .collect()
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
fn multi_contour_conflicted_hints_gate() {
    let start = multi_interior(&OUTER_START, &INNER_START);
    let end = multi_interior(&OUTER_END, &INNER_END);
    // Start outer contour linked to two different end contours.
    let conflicted = multi_morpher(
        start,
        end,
        vec![
            hint("a", (2000.0, 0.0), (2400.0, 0.0)),
            hint("b", (1400.0, 600.0), (2200.0, 600.0)),
            hint("c", (0.0, 0.0), (1000.0, 600.0)),
        ],
    );
    let symbols = vec![conflicted];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

/// Arc-length centroid of a closed polyline from 32 uniform
/// samples (Phoenix `middleOf` rule, computed independently).
fn perimeter_middle(points: &[Pt]) -> Pt {
    let mut total = 0.0;
    let mut lengths = Vec::new();
    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        lengths.push(len);
        total += len;
    }
    let mut sum = (0.0, 0.0);
    for i in 0..32 {
        let mut remaining = total * f64::from(i) / 32.0;
        let mut point = points[0];
        for (seg, len) in lengths.iter().enumerate() {
            if remaining <= *len {
                let a = points[seg];
                let b = points[(seg + 1) % points.len()];
                let t = if *len > 0.0 { remaining / len } else { 0.0 };
                point = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                break;
            }
            remaining -= len;
        }
        sum.0 += point.0;
        sum.1 += point.1;
    }
    (sum.0 / 32.0, sum.1 / 32.0)
}

#[test]
fn partially_hinted_leftover_pairs_by_area_group() {
    // Only the outer contour is hinted; the inner contour pairs
    // as a leftover (same fill/winding group, sole member).
    // Unhinted offsets: A starts at its leftmost anchor (f=0);
    // the Phoenix cost search over B anchors + 48ths selects
    // off_b=1/48 (anchors below are consistent only with it):
    // f=0 (600,600)/(1083,600)->(842,600);
    // f=.25 (1400,600)/(2083,600)->(1742,600);
    // f=.479 (1400,1333)/(2200,1400)->(1800,1367);
    // f=.75 (600,1400)/(1117,1400)->(858,1400).
    let symbols = vec![multi_morpher(
        multi_interior(&OUTER_START, &INNER_START),
        multi_interior(&OUTER_END, &INNER_END),
        vec![hint("a", (2000.0, 0.0), (2400.0, 0.0))],
    )];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    let mid = &bounds[2];
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (200, 0, 2200, 2000)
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
    for expected in [(842, 600), (1742, 600), (1800, 1367), (858, 1400)] {
        assert!(
            anchors.contains(&expected),
            "leftover anchor {expected:?} present"
        );
    }
}

#[test]
fn leftover_extras_grow_and_shrink_from_middle() {
    // End gains a third (triangle) contour in the outer's
    // fill/winding group: hint-linked contours pair first, the
    // triangle grows from its middle (Phoenix pointOutline).
    let triangle: [Pt; 3] = [(900.0, 900.0), (1100.0, 900.0), (1100.0, 1100.0)];
    let mut end3 = multi_interior(&OUTER_END, &INNER_END);
    end3.edges.push(contour_edge(&triangle, 0, 1));
    let symbols = vec![multi_morpher(
        multi_interior(&OUTER_START, &INNER_START),
        end3,
        multi_hints(),
    )];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let shapes: Vec<&swf::Shape> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.as_ref()),
            _ => None,
        })
        .collect();
    let anchors = anchors_of(shapes[2]);
    let (cx, cy) = perimeter_middle(&triangle);
    let grown = (
        f64::midpoint(cx, 1100.0).round() as i32,
        f64::midpoint(cy, 900.0).round() as i32,
    );
    assert!(
        anchors
            .iter()
            .any(|p| (p.0 - grown.0).abs() <= 1 && (p.1 - grown.1).abs() <= 1),
        "grown triangle anchor near {grown:?}"
    );
    let moves = shapes[2]
        .shape
        .iter()
        .filter(|r| matches!(r, swf::ShapeRecord::StyleChange(c) if c.move_to.is_some()))
        .count();
    assert_eq!(moves, 3, "grown contour present in the mid shape");

    // Winding mismatch: end inner reversed never pairs with the
    // start inner — it shrinks to its middle while the reversed
    // contour grows from its own middle.
    let reversed_inner: [Pt; 4] = [
        (1000.0, 600.0),
        (1000.0, 1400.0),
        (2200.0, 1400.0),
        (2200.0, 600.0),
    ];
    let symbols = vec![multi_morpher(
        multi_interior(&OUTER_START, &INNER_START),
        multi_interior(&OUTER_END, &reversed_inner),
        vec![hint("a", (2000.0, 0.0), (2400.0, 0.0))],
    )];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let shapes: Vec<&swf::Shape> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.as_ref()),
            _ => None,
        })
        .collect();
    let anchors = anchors_of(shapes[2]);
    // Start inner shrinks toward its middle (1000,1000):
    // corner (600,600) -> midpoint (800,800).
    assert!(anchors.contains(&(800, 800)), "shrink anchor present");
}

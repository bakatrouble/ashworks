#![allow(
    clippy::cast_possible_truncation,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Shape-matrix morph tests (FLEX-64 follow-up 19): pairing
//! happens in local space; points lerp in document space and
//! map back through the start matrix (Phoenix
//! `morphedShape`). Singular matrices gate.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{EdgeSegment, FillStyleEntry, Matrix2d, MorphHint, ShapeEdge, ShapeInterior};

type Pt = (f64, f64);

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

fn interior(points: &[Pt], matrix: Option<Matrix2d>) -> ShapeInterior {
    ShapeInterior {
        matrix,
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#FF0000"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges: vec![contour(points)],
    }
}

const SQUARE: [Pt; 4] = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)];

fn hint(key: &str, start: Pt, end: Pt) -> MorphHint {
    MorphHint {
        start_point: Some(start),
        end_point: Some(end),
        key: key.to_string(),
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
        "MatrixMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn mid_bounds_and_anchors(
    symbols: &[flex_xfl::SymbolItem],
) -> (Vec<(i32, i32)>, swf::Rectangle<swf::Twips>) {
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds: Vec<swf::Rectangle<swf::Twips>> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.shape_bounds),
            _ => None,
        })
        .collect();
    let shapes: Vec<&swf::Shape> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.as_ref()),
            _ => None,
        })
        .collect();
    let mut points = Vec::new();
    let mut pen = (0i32, 0i32);
    for record in &shapes[2].shape {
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
    (points, bounds[2])
}

#[test]
fn hinted_morph_with_differing_matrices_lerps_in_document_space() {
    // End matrix: scale 2 + translate (10px, 5px) = (200, 100) twips.
    let end_matrix = Matrix2d {
        a: 2.0,
        b: 0.0,
        c: 0.0,
        d: 2.0,
        tx: 10.0,
        ty: 5.0,
    };
    // Hints are document points: end (2000,0) local -> (4200,100).
    let symbols = vec![morpher(
        interior(&SQUARE, None),
        interior(&SQUARE, Some(end_matrix)),
        vec![
            hint("a", (2000.0, 0.0), (4200.0, 100.0)),
            hint("b", (0.0, 2000.0), (200.0, 4100.0)),
        ],
    )];
    let (anchors, mid) = mid_bounds_and_anchors(&symbols);
    // Document lerps at p=0.5 (start matrix identity):
    // (0,0)->(200,100) = (100,50); (2000,0)->(4200,100) = (3100,50);
    // (2000,2000)->(4200,4100) = (3100,3050); (0,2000)->(200,4100) = (100,3050).
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (100, 50, 3100, 3050)
    );
    for expected in [(100, 50), (3100, 50), (3100, 3050), (100, 3050)] {
        assert!(anchors.contains(&expected), "anchor {expected:?} present");
    }
}

#[test]
fn unhinted_automatic_morph_with_differing_matrices() {
    // End local outline splits the bottom edge (5 points) under
    // the same scale+translate matrix; no hints. Automatic
    // offsets are 0 in local space; document lerp as above.
    let end_points: [Pt; 5] = [
        (0.0, 0.0),
        (1000.0, 0.0),
        (2000.0, 0.0),
        (2000.0, 2000.0),
        (0.0, 2000.0),
    ];
    let end_matrix = Matrix2d {
        a: 2.0,
        b: 0.0,
        c: 0.0,
        d: 2.0,
        tx: 10.0,
        ty: 5.0,
    };
    let symbols = vec![morpher(
        interior(&SQUARE, None),
        interior(&end_points, Some(end_matrix)),
        vec![],
    )];
    let (anchors, mid) = mid_bounds_and_anchors(&symbols);
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (100, 50, 3100, 3050)
    );
    // f=0.125 pair: (1000,0) -> doc (2200,100); mid (1600,50).
    assert!(anchors.contains(&(1600, 50)), "split-edge anchor present");
}

#[test]
fn reflection_matrix_morphs_and_singular_gates() {
    // Reflection x -> 2400 - x (det < 0): Phoenix applies any
    // invertible affine; the mid frame collapses to x=1200.
    let mirror = Matrix2d {
        a: -1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 120.0,
        ty: 0.0,
    };
    let symbols = vec![morpher(
        interior(&SQUARE, None),
        interior(&SQUARE, Some(mirror)),
        vec![
            hint("a", (2000.0, 0.0), (400.0, 0.0)),
            hint("b", (0.0, 2000.0), (2400.0, 2000.0)),
        ],
    )];
    let (_, mid) = mid_bounds_and_anchors(&symbols);
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (1200, 0, 1200, 2000),
        "reflection midpoint collapses to the mirror line"
    );
    // (Shrink/grow degenerate-space pins live below.)
    // Singular end matrix (det 0) gates.
    let singular = Matrix2d {
        a: 0.0,
        b: 0.0,
        c: 0.0,
        d: 0.0,
        tx: 0.0,
        ty: 0.0,
    };
    let symbols = vec![morpher(
        interior(&SQUARE, None),
        interior(&SQUARE, Some(singular)),
        vec![hint("a", (2000.0, 0.0), (0.0, 0.0))],
    )];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

// --- Degenerate grow/shrink space pins (Part A audit fix) ---

const INNER: [Pt; 4] = [
    (600.0, 600.0),
    (1400.0, 600.0),
    (1400.0, 1400.0),
    (600.0, 1400.0),
];

fn two_edge_interior(matrix: Option<Matrix2d>, with_inner: bool) -> ShapeInterior {
    let mut edges = vec![contour(&SQUARE)];
    if with_inner {
        let mut inner = contour(&INNER);
        inner.fill_style_0 = 1;
        inner.fill_style_1 = 0;
        edges.push(inner);
    }
    ShapeInterior {
        matrix,
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#FF0000"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges,
    }
}

const MS: Matrix2d = Matrix2d {
    a: 1.0,
    b: 0.0,
    c: 0.0,
    d: 1.0,
    tx: 5.0,
    ty: 0.0,
};
const ME: Matrix2d = Matrix2d {
    a: 2.0,
    b: 0.0,
    c: 0.0,
    d: 2.0,
    tx: 10.0,
    ty: 5.0,
};

#[test]
fn shrink_degenerate_transforms_in_source_space() {
    // Start-only inner contour shrinks to its document-space
    // middle (Ms * (1000,1000) = (1100,1000)); records bake the
    // start matrix, so the mid corner is the document lerp
    // lerp((700,600),(1100,1000)) = (900,800). Applying the END
    // matrix to the degenerate middle instead would collapse
    // toward (1450,1350).
    let symbols = vec![morpher(
        two_edge_interior(Some(MS), true),
        two_edge_interior(Some(ME), false),
        vec![hint("a", (2100.0, 0.0), (4200.0, 100.0))],
    )];
    let (anchors, _) = mid_bounds_and_anchors(&symbols);
    assert!(
        anchors.contains(&(900, 800)),
        "shrink midpoint anchor (document/baked coords)"
    );
    assert!(
        !anchors.contains(&(1350, 1350)),
        "end-space degenerate would land here"
    );
}

#[test]
fn grow_degenerate_transforms_in_source_space() {
    // End-only inner contour grows from its document-space
    // middle (Me * (1000,1000) = (2200,2100)); records bake the
    // start matrix, so the mid corner is the document lerp
    // lerp((2200,2100),(1400,1300)) = (1800,1700). Applying the
    // START matrix to the degenerate middle instead would
    // land at (1250,1150).
    let symbols = vec![morpher(
        two_edge_interior(Some(MS), false),
        two_edge_interior(Some(ME), true),
        vec![hint("a", (2100.0, 0.0), (4200.0, 100.0))],
    )];
    let (anchors, _) = mid_bounds_and_anchors(&symbols);
    assert!(
        anchors.contains(&(1800, 1700)),
        "grow midpoint anchor (document/baked coords)"
    );
    assert!(
        !anchors.contains(&(1150, 1150)),
        "start-space degenerate would land here"
    );
}

#![allow(
    clippy::cast_possible_truncation,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Hinted group morph tests (FLEX-64 follow-up 20 Part B):
//! group children morph indexwise through the existing
//! hinted/automatic paths, hints snapped in document space
//! through each child's own matrix (group matrix dropped at
//! publish, as for static groups).

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{EdgeSegment, FillStyleEntry, Matrix2d, MorphHint, ShapeEdge, ShapeInterior};

type Pt = (f64, f64);

fn contour(points: &[Pt], fill0: u16, fill1: u16) -> ShapeEdge {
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

fn leaf(points: &[Pt], fill0: u16, fill1: u16, matrix: Option<Matrix2d>) -> ShapeInterior {
    ShapeInterior {
        matrix,
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#FF0000"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges: vec![contour(points, fill0, fill1)],
    }
}

fn group_element(children: Vec<ShapeInterior>) -> flex_xfl::TimelineElement {
    let mut el = shape_element(children[0].clone());
    el.kind = flex_xfl::ElementKind::Group;
    el.shape = None;
    el.members = children.into_iter().map(shape_element).collect();
    el
}

fn hint(key: &str, start: Pt, end: Pt) -> MorphHint {
    MorphHint {
        start_point: Some(start),
        end_point: Some(end),
        key: key.to_string(),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

const OUTER: [Pt; 4] = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)];
const OUTER_END: [Pt; 4] = [
    (1000.0, 0.0),
    (3000.0, 0.0),
    (3000.0, 2000.0),
    (1000.0, 2000.0),
];
const INNER: [Pt; 4] = [
    (600.0, 600.0),
    (1400.0, 600.0),
    (1400.0, 1400.0),
    (600.0, 1400.0),
];
const INNER_END: [Pt; 5] = [
    (1000.0, 600.0),
    (1600.0, 600.0),
    (2200.0, 600.0),
    (2200.0, 1400.0),
    (1000.0, 1400.0),
];
const CHILD1_START: Matrix2d = Matrix2d {
    a: 1.0,
    b: 0.0,
    c: 0.0,
    d: 1.0,
    tx: 5.0,
    ty: 0.0,
};
const CHILD1_END: Matrix2d = Matrix2d {
    a: 2.0,
    b: 0.0,
    c: 0.0,
    d: 2.0,
    tx: 10.0,
    ty: 5.0,
};

fn group_morpher(
    start_children: Vec<ShapeInterior>,
    end_children: Vec<ShapeInterior>,
    hints: Vec<MorphHint>,
) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![group_element(start_children)], 0, Some("shape"));
    start_frame.duration = 4;
    start_frame.has_morph_hints = !hints.is_empty();
    start_frame.morph_hints = hints;
    let end_frame = frame_with(vec![group_element(end_children)], 4, None);
    symbol_with(
        "GroupMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
}

fn mid_shape(symbols: &[flex_xfl::SymbolItem]) -> (Vec<(i32, i32)>, swf::Rectangle<swf::Twips>) {
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let shapes: Vec<&swf::Shape> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.as_ref()),
            _ => None,
        })
        .collect();
    let bounds = shapes[2].shape_bounds;
    let mid = shapes[2];
    let mut points = Vec::new();
    let mut pen = (0i32, 0i32);
    for record in &mid.shape {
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
    (points, bounds)
}

#[test]
fn hinted_group_morphs_children_indexwise_with_matrices() {
    // Child 0 (outer): identity -> shifted square, hint a on
    // its corner. Child 1 (inner): translate(100,0)tw ->
    // scale2+translate(200,100)tw with a split top edge;
    // hint b snapped through child-1 matrices:
    // start doc (1400+100, 600) = (1500,600);
    // end doc (2*2200+200, 2*600+100) = (4600,1300).
    // Mid (p=0.5, records baked document coords):
    // child0 bounds (500,0)-(2500,2000);
    // child1 knot anchor doc lerp = (3050,950);
    // child1 corner (1400,1400): doc (1500,1400)/(4600,2900)
    // -> (3050,2150). Overall bounds (500,0,3050,2150).
    let symbols = vec![group_morpher(
        vec![
            leaf(&OUTER, 0, 1, None),
            leaf(&INNER, 1, 0, Some(CHILD1_START)),
        ],
        vec![
            leaf(&OUTER_END, 0, 1, None),
            leaf(&INNER_END, 1, 0, Some(CHILD1_END)),
        ],
        vec![
            hint("a", (2000.0, 0.0), (3000.0, 0.0)),
            hint("b", (1500.0, 600.0), (4600.0, 1300.0)),
        ],
    )];
    let (anchors, mid) = mid_shape(&symbols);
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (500, 0, 3050, 2150)
    );
    assert!(
        anchors.contains(&(3050, 950)),
        "child-1 knot anchor present"
    );
    // Hint a sits on child-0's corner: mid corner (2500,0).
    // (2210,950): child-1 at A fraction .1 / B split anchor
    // (1600,600): doc (1020,600)/(3400,1300).
    assert!(
        anchors.contains(&(2500, 0)),
        "child-0 corner anchor present"
    );
    assert!(
        anchors.contains(&(2210, 950)),
        "child-1 split-anchor anchor present"
    );
}

#[test]
fn automatic_group_morph_pairs_children_indexwise() {
    // No hints: child 0 identical-structure shift, child 1
    // differing vertex count under differing matrices routes
    // through automatic pairing per child.
    let symbols = vec![group_morpher(
        vec![
            leaf(&OUTER, 0, 1, None),
            leaf(&INNER, 1, 0, Some(CHILD1_START)),
        ],
        vec![
            leaf(&OUTER_END, 0, 1, None),
            leaf(&INNER_END, 1, 0, Some(CHILD1_END)),
        ],
        vec![],
    )];
    let (anchors, mid) = mid_shape(&symbols);
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (500, 0, 3050, 2150)
    );
    // Same local outlines as the slice-18 cost-search case:
    // off_b=1/48. Document anchors: f=0 (1533,950);
    // f=.2792 (3050,997); f=.4792 (3050,2117).
    assert!(
        anchors.contains(&(1533, 950)),
        "child-1 automatic start anchor present"
    );
    assert!(
        anchors.contains(&(3050, 997)),
        "child-1 automatic anchor present"
    );
    assert!(
        anchors.contains(&(3050, 2117)),
        "child-1 automatic anchor present"
    );
}

#[test]
fn group_child_mismatch_nested_and_singular_gate() {
    // Child-count mismatch (hinted): gates.
    let mismatched = group_morpher(
        vec![
            leaf(&OUTER, 0, 1, None),
            leaf(&INNER, 1, 0, Some(CHILD1_START)),
        ],
        vec![leaf(&OUTER_END, 0, 1, None)],
        vec![hint("a", (2000.0, 0.0), (3000.0, 0.0))],
    );
    // Nested group child (hinted): gates (depth-1 groups only).
    let nested_start = {
        let mut el = group_element(vec![
            leaf(&OUTER, 0, 1, None),
            leaf(&INNER, 1, 0, Some(CHILD1_START)),
        ]);
        let inner_group = group_element(vec![leaf(&INNER, 1, 0, None)]);
        el.members.push(inner_group);
        el
    };
    let mut nested = group_morpher(
        vec![
            leaf(&OUTER, 0, 1, None),
            leaf(&INNER, 1, 0, Some(CHILD1_START)),
        ],
        vec![
            leaf(&OUTER_END, 0, 1, None),
            leaf(&INNER_END, 1, 0, Some(CHILD1_END)),
        ],
        vec![
            hint("a", (2000.0, 0.0), (3000.0, 0.0)),
            hint("b", (1500.0, 600.0), (4600.0, 1300.0)),
        ],
    );
    nested.timeline.as_mut().unwrap().layers[0].frames[0].elements[0] = nested_start;
    // Singular child matrix (hinted): gates.
    let singular = group_morpher(
        vec![
            leaf(&OUTER, 0, 1, None),
            leaf(
                &INNER,
                1,
                0,
                Some(Matrix2d {
                    a: 0.0,
                    b: 0.0,
                    c: 0.0,
                    d: 0.0,
                    tx: 0.0,
                    ty: 0.0,
                }),
            ),
        ],
        vec![
            leaf(&OUTER_END, 0, 1, None),
            leaf(&INNER_END, 1, 0, Some(CHILD1_END)),
        ],
        vec![
            hint("a", (2000.0, 0.0), (3000.0, 0.0)),
            hint("b", (1500.0, 600.0), (4600.0, 1300.0)),
        ],
    );
    for symbol in [mismatched, nested, singular] {
        let symbols = vec![symbol];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

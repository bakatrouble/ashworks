#![allow(
    clippy::cast_possible_truncation,
    reason = "test expectations round before casting; authored coords are small"
)]
//! Unhinted automatic morph tests (FLEX-64 follow-up 18):
//! differing-structure shape tweens without hints route
//! through Phoenix's automatic pairing (leftmost anchor +
//! centered-cost offset search, leftover grouping). Expected
//! anchors hand-derived from that rule; retained gates gate.

use super::xfl::{frame_with, layer_with, shape_element, solid, symbol_with, timeline_with};
use flex_xfl::{EdgeSegment, FillStyleEntry, ShapeEdge, ShapeInterior};

type Pt = (f64, f64);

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

fn interior(edges: Vec<ShapeEdge>) -> ShapeInterior {
    ShapeInterior {
        matrix: None,
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#FF0000"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![],
        edges,
    }
}

fn auto_morpher(start: ShapeInterior, end: ShapeInterior) -> flex_xfl::SymbolItem {
    let mut start_frame = frame_with(vec![shape_element(start)], 0, Some("shape"));
    start_frame.duration = 4;
    let end_frame = frame_with(vec![shape_element(end)], 4, None);
    symbol_with(
        "AutoMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    )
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

fn mid_anchors(symbols: &[flex_xfl::SymbolItem]) -> (Vec<(i32, i32)>, swf::Rectangle<swf::Twips>) {
    let mut lowerer = flex_media::Lowerer::new(symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let bounds = shape_bounds(&lowerer);
    let shapes: Vec<&swf::Shape> = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineShape(shape) => Some(shape.as_ref()),
            _ => None,
        })
        .collect();
    (anchors_of(shapes[2]), bounds[2])
}

#[test]
fn unhinted_differing_vertex_counts_morph_automatically() {
    // Same-size square shifted +400x with the bottom edge split:
    // automatic offsets are both 0 (cost search aligns corners),
    // fractions pair directly. Mid anchors by fraction:
    // f=0 (0,0)/(400,0)->(200,0); f=.125 (1000,0)/(1400,0)->(1200,0);
    // f=.25 (2000,0)/(2400,0)->(2200,0);
    // f=.5 (2000,2000)/(2400,2000)->(2200,2000);
    // f=.75 (0,2000)/(400,2000)->(200,2000).
    let start = interior(vec![contour_edge(
        &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)],
        0,
        1,
    )]);
    let end = interior(vec![contour_edge(
        &[
            (400.0, 0.0),
            (1400.0, 0.0),
            (2400.0, 0.0),
            (2400.0, 2000.0),
            (400.0, 2000.0),
        ],
        0,
        1,
    )]);
    let symbols = vec![auto_morpher(start, end)];
    let (anchors, mid) = mid_anchors(&symbols);
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (200, 0, 2200, 2000)
    );
    for expected in [(200, 0), (1200, 0), (2200, 0), (2200, 2000), (200, 2000)] {
        assert!(anchors.contains(&expected), "anchor {expected:?} present");
    }
}

#[test]
fn unhinted_cost_search_offset_is_not_an_anchor() {
    // Different-size contours (800x800 -> 1200x800 with split
    // top): the centered-cost search selects off_b=1/48 (not a
    // B anchor fraction), as in the slice-17 leftover case.
    // Mid anchors by fraction with off_b=1/48:
    // f=0 (600,600)/(1083,600)->(842,600);
    // f=.25 (1400,600)/(2083,600)->(1742,600);
    // f=.479 (1400,1333)/(2200,1400)->(1800,1367);
    // f=.75 (600,1400)/(1117,1400)->(858,1400).
    let start = interior(vec![contour_edge(
        &[
            (600.0, 600.0),
            (1400.0, 600.0),
            (1400.0, 1400.0),
            (600.0, 1400.0),
        ],
        0,
        1,
    )]);
    let end = interior(vec![contour_edge(
        &[
            (1000.0, 600.0),
            (1600.0, 600.0),
            (2200.0, 600.0),
            (2200.0, 1400.0),
            (1000.0, 1400.0),
        ],
        0,
        1,
    )]);
    let symbols = vec![auto_morpher(start, end)];
    let (anchors, mid) = mid_anchors(&symbols);
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (800, 600, 1800, 1400)
    );
    for expected in [(842, 600), (1742, 600), (1800, 1367), (858, 1400)] {
        assert!(anchors.contains(&expected), "anchor {expected:?} present");
    }
}

#[test]
fn unhinted_multi_contour_pairs_by_grouping() {
    // Outer + inner contours, no hints anywhere: leftover
    // grouping (fill/winding) pairs outer<->outer and
    // inner<->inner; inner uses automatic offsets (off_b=1/48
    // as in the single-contour case).
    let start = interior(vec![
        contour_edge(
            &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)],
            0,
            1,
        ),
        contour_edge(
            &[
                (600.0, 600.0),
                (1400.0, 600.0),
                (1400.0, 1400.0),
                (600.0, 1400.0),
            ],
            1,
            0,
        ),
    ]);
    let end = interior(vec![
        contour_edge(
            &[
                (400.0, 0.0),
                (2400.0, 0.0),
                (2400.0, 2000.0),
                (400.0, 2000.0),
            ],
            0,
            1,
        ),
        contour_edge(
            &[
                (1000.0, 600.0),
                (1600.0, 600.0),
                (2200.0, 600.0),
                (2200.0, 1400.0),
                (1000.0, 1400.0),
            ],
            1,
            0,
        ),
    ]);
    let symbols = vec![auto_morpher(start, end)];
    let (anchors, mid) = mid_anchors(&symbols);
    assert_eq!(
        (
            mid.x_min.get(),
            mid.y_min.get(),
            mid.x_max.get(),
            mid.y_max.get()
        ),
        (200, 0, 2200, 2000)
    );
    for expected in [(842, 600), (1742, 600), (1800, 1367), (858, 1400)] {
        assert!(
            anchors.contains(&expected),
            "inner anchor {expected:?} present"
        );
    }
}

#[test]
fn unhinted_automatic_retained_gates() {
    let square = |fill: &str| {
        let mut interior = interior(vec![contour_edge(
            &[(0.0, 0.0), (2000.0, 0.0), (2000.0, 2000.0), (0.0, 2000.0)],
            0,
            1,
        )]);
        interior.fills[0].fill = solid(fill);
        interior
    };
    let split_end = |mut interior: ShapeInterior| {
        interior.edges[0] = contour_edge(
            &[
                (400.0, 0.0),
                (1400.0, 0.0),
                (2400.0, 0.0),
                (2400.0, 2000.0),
                (400.0, 2000.0),
            ],
            0,
            1,
        );
        interior
    };
    // Restyle across the span gates (fills must match).
    let restyled = auto_morpher(square("#FF0000"), split_end(square("#00FF00")));
    // Singular shape matrix on a differing-structure pair gates
    // (invertible differing matrices morph; see xfl_matrix_morph).
    let mut moved = split_end(square("#FF0000"));
    moved.matrix = Some(flex_xfl::Matrix2d {
        a: 0.0,
        b: 0.0,
        c: 0.0,
        d: 0.0,
        tx: 10.0,
        ty: 0.0,
    });
    let moved = auto_morpher(square("#FF0000"), moved);
    // Undecodable end edge gates.
    let mut undecodable = split_end(square("#FF0000"));
    undecodable.edges[0].decodable = false;
    let undecodable = auto_morpher(square("#FF0000"), undecodable);
    // Differing-structure group elements gate (groups are not
    // routed through automatic pairing).
    let group = |interior: ShapeInterior| {
        let mut el = shape_element(interior.clone());
        el.kind = flex_xfl::ElementKind::Group;
        let member = shape_element(interior);
        el.shape = None;
        el.members = vec![member];
        el
    };
    let mut group_start = frame_with(vec![group(square("#FF0000"))], 0, Some("shape"));
    group_start.duration = 4;
    let group_end = frame_with(vec![group(split_end(square("#FF0000")))], 4, None);
    let grouped = symbol_with(
        "GroupedMorpher",
        timeline_with(vec![layer_with(
            "Art",
            flex_xfl::LayerType::Normal,
            vec![group_start, group_end],
        )]),
    );
    for symbol in [restyled, moved, undecodable, grouped] {
        let symbols = vec![symbol];
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

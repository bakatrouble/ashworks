//! Unit tests for `flex_media::xfl` (public API only): DOMShape
//! lowering of solid fills/strokes + decoded edges.

use flex_media::{lower_shape, shape_payload};
use flex_xfl::{
    EdgeSegment, FillKind, FillStyleEntry, Matrix2d, ShapeEdge, ShapeInterior, StrokeStyleEntry,
};

fn solid(hex: &str) -> FillKind {
    FillKind::Solid {
        color: Some(hex.to_string()),
        alpha: None,
    }
}

fn rect_interior() -> ShapeInterior {
    ShapeInterior {
        matrix: Some(Matrix2d {
            tx: 2.15,
            ty: -13.45,
            ..Matrix2d::default()
        }),
        fills: vec![FillStyleEntry {
            index: 1,
            fill: solid("#D6D6D6"),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        strokes: vec![StrokeStyleEntry {
            index: 1,
            weight: Some(1.0),
            paint: solid("#000000"),
            stroke_raw_attrs: [("scaleMode".to_string(), "normal".to_string())].into(),
            raw_attrs: std::collections::BTreeMap::new(),
        }],
        edges: vec![ShapeEdge {
            fill_style_0: 0,
            fill_style_1: 1,
            stroke_style: 1,
            segments: vec![
                EdgeSegment::MoveTo(0.0, 0.0),
                EdgeSegment::LineTo(906.0, 0.0),
                EdgeSegment::LineTo(906.0, 447.0),
                EdgeSegment::LineTo(0.0, 447.0),
                EdgeSegment::LineTo(0.0, 0.0),
            ],
            edges_raw: None,
            cubics_raw: None,
            decodable: true,
            raw_attrs: std::collections::BTreeMap::new(),
        }],
    }
}

#[test]
fn rect_shape_lowers_with_matrix_and_bounds() {
    // Mirrors the measured animtoolsV40 rect: matrix translation
    // (2.15,-13.45)px baked, 1px stroke -> 20 twips, shape bounds
    // expanded by half the stroke width, scaling-strokes flag -> v4.
    let shape = lower_shape(&rect_interior()).expect("lowered");
    assert_eq!(shape.version, 4);
    assert!(shape.flags.contains(swf::ShapeFlag::HAS_SCALING_STROKES));
    assert_eq!(shape.edge_bounds.x_min, swf::Twips::new(43));
    assert_eq!(shape.edge_bounds.y_min, swf::Twips::new(-269));
    assert_eq!(shape.shape_bounds.x_min, swf::Twips::new(33));
    assert_eq!(shape.shape_bounds.y_max, swf::Twips::new(447 - 269 + 10));
    assert_eq!(shape.shape.len(), 5);
    let swf::ShapeRecord::StyleChange(first) = &shape.shape[0] else {
        panic!("first record must be a style change");
    };
    assert_eq!(first.fill_style_1, Some(1));
    assert_eq!(first.line_style, Some(1));
    assert!(shape_payload(&shape).is_some());
}

#[test]
fn plain_shape_lowers_as_version1_without_stroke_expansion() {
    let mut interior = rect_interior();
    interior.matrix = None;
    interior.strokes.clear();
    interior.edges[0].stroke_style = 0;
    let shape = lower_shape(&interior).expect("lowered");
    assert_eq!(shape.version, 1);
    assert_eq!(shape.shape_bounds, shape.edge_bounds);
}

#[test]
fn gradient_and_cubic_interiors_are_gated() {
    let mut interior = rect_interior();
    interior.fills[0].fill = FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix: None,
        entries: vec![],
    };
    assert!(lower_shape(&interior).is_none());
    let mut interior = rect_interior();
    interior.edges[0].decodable = false;
    interior.edges[0].segments.clear();
    interior.edges[0].cubics_raw = Some("!0 0(;1,2 3,4 5,6q0 0Q1 2q3 4);".to_string());
    assert!(lower_shape(&interior).is_none());
}

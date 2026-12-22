//! Shapefixer tests: advanced records,
//! `PathArea`, `PathConverterApp` conversions
//! .

use ffdec_lib::flash::math::bezier_edge::BezierEdge;
use ffdec_lib::flash::math::point2d::Point2d;
use ffdec_lib::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_lib::flash::xfl::shapefixer::path_area::orientation_single_closed_edges;
use ffdec_lib::flash::xfl::shapefixer::path_area::{
    Orientation, PathSegment, orientation_single_closed, orientations,
};
use ffdec_lib::flash::xfl::shapefixer::path_converter_app::{edge_text_to_path, path_to_edge_text};
use ffdec_lib::flash::xfl::shapefixer::shape_record_advanced::ShapeRecordAdvanced;

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn advanced_records_round_trip() {
    let curved = CurvedEdgeRecord {
        control_delta_x: 3,
        control_delta_y: -4,
        anchor_delta_x: 5,
        anchor_delta_y: 6,
        ..CurvedEdgeRecord::default()
    };
    let adv = ShapeRecordAdvanced::create_from_shape_record(&ShapeRecord::Curved(curved.clone()));
    let adv = adv.expect("curved converts");
    assert!(approx(adv.change_x(10.0), 18.0));
    assert!(approx(adv.change_y(10.0), 12.0));
    match adv.to_basic_record() {
        ShapeRecord::Curved(back) => assert_eq!(back.control_delta_x, 3),
        other => panic!("expected curved, got {other:?}"),
    }

    let straight = ShapeRecord::Straight(StraightEdgeRecord {
        general_line_flag: true,
        delta_x: 0,
        delta_y: 7,
        ..StraightEdgeRecord::default()
    });
    let adv = ShapeRecordAdvanced::create_from_shape_record(&straight).expect("straight converts");
    match adv.to_basic_record() {
        ShapeRecord::Straight(back) => {
            assert!(
                back.vert_line_flag,
                "simplify makes delta_x==0 vertical: {back:?}"
            );
            assert_eq!(back.delta_y, 7);
        }
        other => panic!("expected straight, got {other:?}"),
    }

    let end = ShapeRecord::End(EndShapeRecord::default());
    assert!(ShapeRecordAdvanced::create_from_shape_record(&end).is_none());
}

#[test]
fn path_area_orientations() {
    let square = vec![
        PathSegment::MoveTo(Point2d::new(0.0, 0.0)),
        PathSegment::LineTo(Point2d::new(10.0, 0.0)),
        PathSegment::LineTo(Point2d::new(10.0, 10.0)),
        PathSegment::LineTo(Point2d::new(0.0, 10.0)),
        PathSegment::Close,
    ];
    let (orientation, area) = orientation_single_closed(&square);
    assert_eq!(orientation, Orientation::Clockwise);
    assert!(approx(area, 100.0));

    let mut reversed = square.clone();
    reversed.reverse();
    // Rebuild reversed ring explicitly (segment order matters less than points).
    let ccw = vec![
        PathSegment::MoveTo(Point2d::new(0.0, 0.0)),
        PathSegment::LineTo(Point2d::new(0.0, 10.0)),
        PathSegment::LineTo(Point2d::new(10.0, 10.0)),
        PathSegment::LineTo(Point2d::new(10.0, 0.0)),
        PathSegment::Close,
    ];
    let _ = reversed;
    let (orientation, area) = orientation_single_closed(&ccw);
    assert_eq!(orientation, Orientation::CounterClockwise);
    assert!(approx(area, 100.0));

    let open = vec![
        PathSegment::MoveTo(Point2d::new(0.0, 0.0)),
        PathSegment::LineTo(Point2d::new(10.0, 0.0)),
    ];
    let (mut result, mut areas) = (Vec::new(), Vec::new());
    orientations(&open, &mut result, &mut areas);
    assert_eq!(result, vec![Orientation::OpenContour]);
    assert_eq!(areas, vec![0.0]);

    let degenerate = vec![
        PathSegment::MoveTo(Point2d::new(0.0, 0.0)),
        PathSegment::LineTo(Point2d::new(10.0, 0.0)),
        PathSegment::Close,
    ];
    let (orientation, area) = orientation_single_closed(&degenerate);
    assert_eq!(orientation, Orientation::Degenerate);
    assert_eq!(area, 0.0);
}

#[test]
fn path_area_quad_contour_via_edges() {
    // Triangle with a quadratic hypotenuse bulging outward;
    // flattened area stays near the chord triangle (area 50).
    let contour = vec![
        BezierEdge::line(0.0, 0.0, 10.0, 0.0),
        BezierEdge::line(10.0, 0.0, 10.0, 10.0),
        BezierEdge::quad(10.0, 10.0, 0.0, 10.0, 0.0, 0.0),
    ];
    let (orientation, area) = orientation_single_closed_edges(&contour);
    assert_eq!(orientation, Orientation::Clockwise);
    // True curved area is 83.33; 0.5-flatness flattening lands near it.
    assert!((area - 83.333).abs() < 3.0, "area={area}");
}

#[test]
fn path_converter_conversions() {
    // #A.80 = 10 + 128/256 = 10.5; #1.40 = 1.25.
    assert_eq!(edge_text_to_path("!#A.80|#1.40[Q"), "M10.5L1.25QQ");
    // Edge wrapper stripping.
    let text = "  <Edge fillStyle0=\"0\" fillStyle1=\"1\" edges=\"!#A.80\"/>";
    assert_eq!(edge_text_to_path(text), "M10.5");
    // Sign extension at bit 23.
    assert_eq!(edge_text_to_path("#800000.0"), "-8388608");
    // Reverse mapping.
    assert_eq!(path_to_edge_text("M10.5L1.25QQ"), "!10.5|1.25[[");
}

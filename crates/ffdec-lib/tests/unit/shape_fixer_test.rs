//! `ShapeFixer` pipeline
//! (crossing splits in sweep + old detectors,
//! tiny-loop removal, morph hook integration)
//! .

use ffdec_lib::flash::math::bezier_edge::BezierEdge;
use ffdec_lib::flash::types::fill_style::FillStyle;
use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;
use ffdec_lib::flash::xfl::shapefixer::morph_shape_fixer::MorphShapeFixer;
use ffdec_lib::flash::xfl::shapefixer::shape_fixer::FixWithOptionsInputs;
use ffdec_lib::flash::xfl::shapefixer::shape_fixer::{NoHook, ShapeFixer};
use ffdec_lib::flash::xfl::shapefixer::shape_record_advanced::ShapeRecordAdvanced;

fn straight(dx: i32, dy: i32, vert: bool) -> ShapeRecord {
    ShapeRecord::Straight(StraightEdgeRecord {
        general_line_flag: !vert,
        vert_line_flag: vert,
        delta_x: dx,
        delta_y: dy,
        ..StraightEdgeRecord::default()
    })
}

fn header(fill0: bool) -> Vec<ShapeRecord> {
    let v = vec![
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_line_style: true,
            state_fill_style0: true,
            state_fill_style1: true,
            ..StyleChangeRecord::default()
        }),
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_new_styles: true,
            fill_styles: Some(FillStyleArray {
                fill_styles: vec![FillStyle::default()],
            }),
            state_fill_style1: true,
            fill_style1: 1,
            state_fill_style0: fill0,
            fill_style0: i32::from(fill0),
            state_move_to: true,
            ..StyleChangeRecord::default()
        }),
    ];
    v
}

fn move_to(x: i32, y: i32) -> ShapeRecord {
    ShapeRecord::StyleChange(StyleChangeRecord {
        state_move_to: true,
        move_delta_x: x,
        move_delta_y: y,
        ..StyleChangeRecord::default()
    })
}

fn edge_endpoints(records: &[ShapeRecordAdvanced]) -> Vec<(f64, f64)> {
    let mut ends = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for rec in records {
        x = rec.change_x(x);
        y = rec.change_y(y);
        if matches!(
            rec,
            ShapeRecordAdvanced::Straight(_) | ShapeRecordAdvanced::Curved(_)
        ) {
            ends.push((x, y));
        }
    }
    ends
}

#[test]
fn shape_fixer_splits_crossing_edges() {
    let mut records = header(false);
    // Triangle (0,0)->(10,10)->(10,0)->(0,0), then crossing segment.
    records.extend([
        straight(10, 10, false),
        straight(0, -10, true),
        straight(-10, 0, false),
        move_to(0, 10),
        straight(10, -10, false),
        ShapeRecord::End(EndShapeRecord::default()),
    ]);
    let base = FillStyleArray {
        fill_styles: vec![FillStyle::default()],
    };
    let out = ShapeFixer::default().fix(&records, 3, &base, &LineStyleArray::V1(Vec::new()), false);
    let ends = edge_endpoints(&out);
    assert!(ends.len() >= 5, "crossing split adds edges: {ends:?}");
    assert!(
        ends.iter()
            .any(|(x, y)| (*x - 5.0).abs() < 1e-9 && (*y - 5.0).abs() < 1e-9),
        "split point (5,5) present: {ends:?}"
    );
}

#[test]
fn shape_fixer_legacy_detector_splits_crossing() {
    let mut shapes = vec![
        vec![BezierEdge::line(0.0, 0.0, 10.0, 10.0)],
        vec![BezierEdge::line(0.0, 10.0, 10.0, 0.0)],
    ];
    ShapeFixer::detect_overlapping_edges_legacy(&mut shapes, &[0, 0], &[1, 1], &[0, 0], &[0, 0]);
    assert_eq!(shapes[0].len(), 2, "{:?}", shapes[0]);
    assert_eq!(shapes[1].len(), 2, "{:?}", shapes[1]);
    let end0 = *shapes[0][0].get_end_point();
    assert!(
        (end0.x - 5.0).abs() < 1e-9 && (end0.y - 5.0).abs() < 1e-9,
        "{end0:?}"
    );
}

#[test]
fn shape_fixer_removes_tiny_fill_loop() {
    let mut records = header(false);
    records.extend([
        straight(100, 0, false),
        straight(2, 0, false),
        straight(-2, 0, false),
        straight(0, 100, true),
        straight(-100, 0, false),
        straight(0, -100, true),
        ShapeRecord::End(EndShapeRecord::default()),
    ]);
    let base = FillStyleArray {
        fill_styles: vec![FillStyle::default()],
    };
    let out = ShapeFixer::default().fix_with_options(&FixWithOptionsInputs {
        records: &records,
        shape_num: 3,
        base_fill_styles: &base,
        base_line_styles: &LineStyleArray::V1(Vec::new()),
        was_small: false,
        tiny_fill_loop_span: 10.0,
        fix_shapes: false,
        hook: &NoHook,
    });
    let ends = edge_endpoints(&out);
    assert!(
        !ends
            .iter()
            .any(|(x, y)| (*x - 102.0).abs() < 1e-9 && *y == 0.0),
        "tiny loop endpoint removed: {ends:?}"
    );
    assert!(
        ends.iter()
            .any(|(x, y)| (*x - 100.0).abs() < 1e-9 && (*y - 100.0).abs() < 1e-9)
    );
}

#[test]
fn shape_fixer_morph_hook_extracts_hole() {
    let mut records = header(true);
    records.extend([
        // Outer square 0..40 (fill0=1, fill1=1 from header).
        straight(40, 0, false),
        straight(0, 40, true),
        straight(-40, 0, false),
        straight(0, -40, true),
        move_to(15, 15),
        // Inner square 15..25.
        straight(10, 0, false),
        straight(0, 10, true),
        straight(-10, 0, false),
        straight(0, -10, true),
        ShapeRecord::End(EndShapeRecord::default()),
    ]);
    let base = FillStyleArray {
        fill_styles: vec![FillStyle::default()],
    };
    let out = ShapeFixer::default().fix_with_options(&FixWithOptionsInputs {
        records: &records,
        shape_num: 3,
        base_fill_styles: &base,
        base_line_styles: &LineStyleArray::V1(Vec::new()),
        was_small: false,
        tiny_fill_loop_span: 0.0,
        fix_shapes: false,
        hook: &MorphShapeFixer,
    });
    let hole_style = out.iter().any(|rec| {
        matches!(rec, ShapeRecordAdvanced::StyleChange(s)
            if s.state_fill_style0 && s.fill_style0 == 0
                && s.state_fill_style1 && s.fill_style1 == 1
                && !s.state_new_styles)
    });
    assert!(hole_style, "hole re-emitted with fill0=0/fill1=1: {out:?}");
}

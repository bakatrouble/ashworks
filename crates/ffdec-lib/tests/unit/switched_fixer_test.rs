//! `SwitchedFillSidesFixer`
//! (non-float) fill-side normalization
//! .

use ffdec_lib::flash::exporters::shape::i_edge::IEdge;
use ffdec_lib::flash::math::bezier_edge::BezierEdge;
use ffdec_lib::flash::types::fill_style::FillStyle;
use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;
use ffdec_lib::flash::xfl::shapefixer::switched_fill_sides_fixer::polygon_area;
use ffdec_lib::flash::xfl::shapefixer::switched_fill_sides_fixer_fix::FixSwitchedFillsInputs;
use ffdec_lib::flash::xfl::shapefixer::switched_fill_sides_fixer_fix::fix_switched_fills;

fn straight(dx: i32, dy: i32, vert: bool) -> ShapeRecord {
    ShapeRecord::Straight(StraightEdgeRecord {
        general_line_flag: !vert,
        vert_line_flag: vert,
        delta_x: dx,
        delta_y: dy,
        ..StraightEdgeRecord::default()
    })
}

fn square_records_ccw() -> Vec<ShapeRecord> {
    vec![
        // All-zero reset creating exporter group 0.
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_line_style: true,
            state_fill_style0: true,
            state_fill_style1: true,
            ..StyleChangeRecord::default()
        }),
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_new_styles: true,
            state_fill_style1: true,
            fill_style1: 1,
            state_move_to: true,
            ..StyleChangeRecord::default()
        }),
        // (0,0) -> (0,10) -> (10,10) -> (10,0) -> (0,0)
        straight(0, 10, true),
        straight(10, 0, false),
        straight(0, -10, true),
        straight(-10, 0, false),
        ShapeRecord::End(EndShapeRecord::default()),
    ]
}

#[test]
fn polygon_area_shoelace() {
    let edges = vec![
        IEdge::Straight {
            from_x: 0,
            from_y: 0,
            to_x: 10,
            to_y: 0,
            line_style_idx: 0,
            fill_style_idx: 1,
        },
        IEdge::Straight {
            from_x: 10,
            from_y: 0,
            to_x: 10,
            to_y: 10,
            line_style_idx: 0,
            fill_style_idx: 1,
        },
        IEdge::Straight {
            from_x: 10,
            from_y: 10,
            to_x: 0,
            to_y: 10,
            line_style_idx: 0,
            fill_style_idx: 1,
        },
        IEdge::Straight {
            from_x: 0,
            from_y: 10,
            to_x: 0,
            to_y: 0,
            line_style_idx: 0,
            fill_style_idx: 1,
        },
    ];
    assert_eq!(polygon_area(&edges), 100.0);
}

#[test]
fn switched_fixer_swaps_ccw_fill_to_side0() {
    let mut records = square_records_ccw();
    // Attach the new-styles fill array to record 1.
    if let ShapeRecord::StyleChange(scr) = &mut records[1] {
        scr.fill_styles = Some(FillStyleArray {
            fill_styles: vec![FillStyle::default()],
        });
    }
    let base_fills = FillStyleArray {
        fill_styles: vec![FillStyle::default()],
    };
    let shapes = vec![vec![
        BezierEdge::line(0.0, 0.0, 0.0, 10.0),
        BezierEdge::line(0.0, 10.0, 10.0, 10.0),
        BezierEdge::line(10.0, 10.0, 10.0, 0.0),
        BezierEdge::line(10.0, 0.0, 0.0, 0.0),
    ]];
    let mut shapes = shapes;
    let mut fill0 = vec![0_i32];
    let mut fill1 = vec![1_i32];
    fix_switched_fills(FixSwitchedFillsInputs {
        shape_num: 3,
        records: &records,
        fill_styles: &base_fills,
        line_styles: &LineStyleArray::V1(Vec::new()),
        shapes: &mut shapes,
        fill_styles0: &mut fill0,
        fill_styles1: &mut fill1,
        layers: &[0],
    });
    assert_eq!(
        (fill0[0], fill1[0]),
        (1, 0),
        "CCW square fill moves to side 0"
    );
}

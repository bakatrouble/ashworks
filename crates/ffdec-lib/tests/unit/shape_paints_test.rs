//! Slice-8 tests: `ShapePaints` + `ShapeLayers`
//! (FLEX-157 lane=shapefix final slice).

use ffdec_lib::flash::math::area::WindingRule;
use ffdec_lib::flash::types::fill_style::FillStyle;
use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
use ffdec_lib::flash::types::line_style::LineStyle;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::shape_layers::ShapeLayers;
use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;
use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
use ffdec_lib::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;
use ffdec_lib::flash::xfl::shape_paints::ShapePaints;

fn straight(dx: i32, dy: i32, vert: bool) -> ShapeRecord {
    ShapeRecord::Straight(StraightEdgeRecord {
        general_line_flag: !vert,
        vert_line_flag: vert,
        delta_x: dx,
        delta_y: dy,
        ..StraightEdgeRecord::default()
    })
}

fn style(fill1: i32) -> ShapeRecord {
    ShapeRecord::StyleChange(StyleChangeRecord {
        state_fill_style1: true,
        fill_style1: fill1,
        ..StyleChangeRecord::default()
    })
}

fn move_to(x: i32, y: i32) -> ShapeRecord {
    ShapeRecord::StyleChange(StyleChangeRecord {
        state_move_to: true,
        move_delta_x: x,
        move_delta_y: y,
        ..StyleChangeRecord::default()
    })
}

fn square(dx: i32, dy: i32) -> Vec<ShapeRecord> {
    vec![
        straight(dx, 0, false),
        straight(0, dy, true),
        straight(-dx, 0, false),
        straight(0, -dy, true),
    ]
}

fn two_fill_shape(overlap: bool) -> ShapeWithStyle {
    let mut records = vec![style(1), move_to(0, 0)];
    records.extend(square(10, 10));
    records.push(style(2));
    records.push(move_to(
        if overlap { 5 } else { 20 },
        if overlap { 5 } else { 20 },
    ));
    records.extend(square(10, 10));
    records.push(ShapeRecord::StyleChange(StyleChangeRecord {
        state_line_style: true,
        line_style: 1,
        state_move_to: true,
        move_delta_x: 0,
        move_delta_y: 0,
        ..StyleChangeRecord::default()
    }));
    records.push(straight(30, 0, false));
    records.push(ShapeRecord::End(EndShapeRecord::default()));
    ShapeWithStyle {
        fill_styles: FillStyleArray {
            fill_styles: vec![FillStyle::default(), FillStyle::default()],
        },
        line_styles: LineStyleArray::V1(vec![LineStyle::default()]),
        shape_records: records,
        ..ShapeWithStyle::default()
    }
}

#[test]
fn paints_splits_fills_and_strokes() {
    let shape = two_fill_shape(true);
    assert!(ShapePaints::has_overlapping_fills(
        3,
        &shape,
        WindingRule::EvenOdd
    ));
    let paints = ShapePaints::paints(3, &shape, WindingRule::EvenOdd).expect("paints build");
    assert_eq!(paints.len(), 3, "2 fills + 1 stroke paint");
    assert_eq!(paints[0].fill_styles.fill_styles.len(), 1);
    assert_eq!(paints[1].fill_styles.fill_styles.len(), 1);
    // Fill paints start with a move carrying fillStyle0=1.
    match &paints[0].shape_records[0] {
        ShapeRecord::StyleChange(scr) => {
            assert!(scr.state_move_to && scr.state_fill_style0 && scr.fill_style0 == 1);
        }
        other => panic!("expected move style change, got {other:?}"),
    }
    // Stroke paint carries the single line style.
    match &paints[2].line_styles {
        LineStyleArray::V1(v) => assert_eq!(v.len(), 1),
        LineStyleArray::V2(v) => assert_eq!(v.len(), 1),
    }

    let disjoint = two_fill_shape(false);
    assert!(!ShapePaints::has_overlapping_fills(
        3,
        &disjoint,
        WindingRule::EvenOdd
    ));
}

#[test]
fn morph_overlap_probes_ratios_via_get_shape_at_ratio() {
    use std::cell::RefCell;

    // Fewer than two morph fills: Java returns
    // false without probing any ratio.
    assert!(!ShapePaints::has_overlapping_fills_morph(1, 1, |_: i32| {
        panic!("ratio must not be probed")
    }));

    // Ratios probe in order 0, 32768, 65535 with
    // shapeNum 3 (morph 1 -> 3); overlap appears
    // only at the midpoint shape.
    let probed: RefCell<Vec<i32>> = RefCell::new(Vec::new());
    let found = ShapePaints::has_overlapping_fills_morph(1, 2, |ratio: i32| {
        probed.borrow_mut().push(ratio);
        two_fill_shape(ratio == 32768)
    });
    assert!(found);
    assert_eq!(*probed.borrow(), vec![0, 32768]);

    // Morph 2 maps to shapeNum 4 (V2 line array);
    // a real tag closure interpolates through the
    // ported MorphShapeTag.getShapeAtRatio.
    let mut tag = ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag::new();
    tag.morph_fill_styles.fill_styles = vec![
        ffdec_lib::flash::types::morph_fill_style::MorphFillStyle::default(),
        ffdec_lib::flash::types::morph_fill_style::MorphFillStyle::default(),
    ];
    let probed2: RefCell<Vec<i32>> = RefCell::new(Vec::new());
    let none_found = ShapePaints::has_overlapping_fills_morph(1, 2, |ratio: i32| {
        probed2.borrow_mut().push(ratio);
        tag.get_shape_at_ratio(ratio)
    });
    assert!(!none_found);
    assert_eq!(*probed2.borrow(), vec![0, 32768, 65535]);
}

#[test]
fn coincident_fill_edges_detected() {
    let mut records = vec![
        ShapeRecord::StyleChange(StyleChangeRecord {
            state_fill_style0: true,
            fill_style0: 1,
            state_fill_style1: true,
            fill_style1: 2,
            state_move_to: true,
            ..StyleChangeRecord::default()
        }),
        move_to(0, 0),
    ];
    records.extend(square(10, 10));
    records.push(move_to(10, 0));
    records.extend(square(10, 10));
    records.push(ShapeRecord::End(EndShapeRecord::default()));
    let shape = ShapeWithStyle {
        shape_records: records,
        ..ShapeWithStyle::default()
    };
    assert!(ShapePaints::has_coincident_fill_edges(&shape));

    let single = ShapeWithStyle {
        shape_records: {
            let mut r = vec![move_to(0, 0)];
            // fill0 == fill1 == 0 here, so edges are not tracked.
            r.extend(square(10, 10));
            r.push(ShapeRecord::End(EndShapeRecord::default()));
            r
        },
        ..ShapeWithStyle::default()
    };
    assert!(!ShapePaints::has_coincident_fill_edges(&single));
}

#[test]
fn shape_layers_split_banks_and_filter_empty() {
    let bank = |fill: FillStyle| StyleChangeRecord {
        state_new_styles: true,
        fill_styles: Some(FillStyleArray {
            fill_styles: vec![fill],
        }),
        state_fill_style0: true,
        fill_style0: 1,
        state_move_to: true,
        ..StyleChangeRecord::default()
    };
    let mut records = vec![
        ShapeRecord::StyleChange(bank(FillStyle::default())),
        straight(10, 0, false),
        straight(0, 10, true),
        straight(-10, 0, false),
        straight(0, -10, true),
        // Empty bank in the middle.
        ShapeRecord::StyleChange(bank(FillStyle::default())),
        ShapeRecord::StyleChange(bank(FillStyle::default())),
        straight(5, 0, false),
        straight(0, 5, true),
        straight(-5, 0, false),
        straight(0, -5, true),
        ShapeRecord::End(EndShapeRecord::default()),
    ];
    records.shrink_to_fit();
    let source = ShapeWithStyle {
        shape_records: records,
        ..ShapeWithStyle::default()
    };
    let layers = ShapeLayers::split(&source, 3);
    // Initial empty bank + bank1 + empty middle bank + bank3.
    assert_eq!(layers.len(), 4, "empty banks kept by split");
    let painted = ShapePaints::split_layers(&source, 3);
    assert_eq!(painted.len(), 2, "split_layers drops the empty bank");
    for layer in &painted {
        assert!(ShapeLayers::has_edges(layer));
        assert_eq!(layer.fill_styles.fill_styles.len(), 1);
    }
}

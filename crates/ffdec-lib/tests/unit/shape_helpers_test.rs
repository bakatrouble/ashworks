// SPDX-License-Identifier: LGPL-3.0-or-later
//! SHAPE bounds/stroke helpers +
//! StyleChangeRecord.calculateBits (FLEX-218
//! tags2 slice 9; Java `SHAPE.java:101-114,210-212`,
//! `SHAPERECORD.getMaxStrokeWidth` :548-575,
//! `StyleChangeRecord.calculateBits/isTooLarge`
//! StyleChangeRecord.java:146-157).

use ffdec_lib::flash::types::line_style::LineStyle;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::rect::Rect;
use ffdec_lib::flash::types::shape::Shape;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
use ffdec_lib::flash::types::shaperecords::style_change_record::StyleChangeRecord;

#[test]
fn style_change_calculate_bits_and_too_large() {
    let mut rec = StyleChangeRecord {
        state_move_to: true,
        move_delta_x: 1,
        move_delta_y: -1,
        ..StyleChangeRecord::default()
    };
    rec.calculate_bits();
    // Signed bits for (1, -1): max(2, 1) = 2.
    assert_eq!(rec.move_bits, 2);
    assert!(!rec.is_too_large());

    // No move: never too large (Java guard).
    let mut still = StyleChangeRecord {
        move_delta_x: 100_000,
        ..StyleChangeRecord::default()
    };
    assert!(!still.is_too_large());

    // UB[5] bounds the bit *count* (0..=31), so
    // only a near-i32::MAX delta exceeds it.
    rec.move_delta_x = 1 << 30;
    assert!(rec.is_too_large(), "32 signed bits exceed UB[5] count");
}

#[test]
fn shape_bounds_and_max_stroke_width() {
    // Empty shape: zero rect (bounds walk defaults).
    let empty = Shape::default();
    assert_eq!(empty.get_edge_bounds(), Rect::new(0, 0, 0, 0));
    assert_eq!(empty.get_max_stroke_width(1), 0);

    // Style change introducing a width-20 line
    // and selecting it.
    let shape = Shape {
        shape_records: vec![ShapeRecord::StyleChange(StyleChangeRecord {
            state_new_styles: true,
            state_line_style: true,
            line_style: 1,
            line_styles: Some(LineStyleArray::V1(vec![LineStyle {
                width: 20,
                color: None,
            }])),
            ..StyleChangeRecord::default()
        })],
        ..Shape::default()
    };
    assert_eq!(shape.get_max_stroke_width(1), 20);
    assert_eq!(
        ShapeRecord::get_max_stroke_width(&shape.shape_records, None, 4),
        0,
        "shapeNum>3 reads the V2 array (absent here)"
    );
}

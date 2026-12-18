// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-28 tests: DefineShape + shape readers.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::fill_style::{FillGradient, FillStyle};
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::rgba::Rgba;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;

#[allow(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[allow(clippy::unwrap_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> ffdec_lib::flash::tags::tag_stub::TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[allow(clippy::unwrap_used, reason = "test helper builds in-memory bytes")]
fn stream_for(bytes: Vec<u8>) -> SwfInputStream<'static> {
    let data: Arc<[u8]> = Arc::from(bytes);
    let leaked: &'static Arc<[u8]> = Box::leak(Box::new(data));
    SwfInputStream::new(leaked)
}

#[test]
fn define_shape_records_parse() {
    // shapeId 10, RECT nbits5, one solid fill
    // (red), one line style (width 20, blue),
    // numFillBits=numLineBits=1, records: move
    // (-3,5), straight general (2,-1), curved
    // ((-1,1),(-2,-2)), end.
    let payload = [
        0x0a, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x01, 0x14, 0x00, 0x00,
        0x00, 0xff, 0x11, 0x04, 0x9a, 0xb8, 0xd7, 0x83, 0x68, 0x00,
    ];
    match resolve_tag(&stub_for(2, &payload)) {
        ResolvedTag::DefineShape(tag) => assert_define_shape_fields(&tag),
        other => panic!("expected DefineShape, got {other:?}"),
    }
}

fn assert_define_shape_fields(tag: &ffdec_lib::flash::tags::define_shape_tag::DefineShapeTag) {
    assert_eq!(tag.shape_id, 10);
    assert_eq!(tag.shape_bounds.nbits, 5);
    assert_eq!(tag.shape_bounds.x_min, 1);
    assert_eq!(tag.shapes.fill_styles.fill_styles.len(), 1);
    let fill = &tag.shapes.fill_styles.fill_styles[0];
    assert_eq!(fill.fill_style_type, FillStyle::SOLID);
    assert_eq!(fill.color, Some(Rgba::new(255, 0, 0, 255)));
    match &tag.shapes.line_styles {
        LineStyleArray::V1(styles) => {
            assert_eq!(styles.len(), 1);
            assert_eq!(styles[0].width, 20);
            assert_eq!(styles[0].color, Some(Rgba::new(0, 0, 255, 255)));
        }
        LineStyleArray::V2(_) => panic!("expected V1 line styles"),
    }
    assert_eq!(tag.shapes.num_fill_bits, 1);
    assert_eq!(tag.shapes.num_line_bits, 1);
    assert_eq!(tag.shape_records().len(), 4);
    assert_move_record(tag);
    assert_edge_records(tag);
    let mut needed: HashSet<i32> = HashSet::new();
    tag.get_needed_characters(&mut needed);
    assert!(needed.is_empty());
}

#[allow(clippy::unwrap_used, reason = "record present by construction")]
fn assert_move_record(tag: &ffdec_lib::flash::tags::define_shape_tag::DefineShapeTag) {
    match &tag.shape_records()[0] {
        ShapeRecord::StyleChange(scr) => {
            assert!(scr.state_move_to);
            assert!(!scr.state_new_styles);
            assert_eq!(scr.move_bits, 4);
            assert_eq!(scr.move_delta_x, -3);
            assert_eq!(scr.move_delta_y, 5);
            assert_eq!(scr.change_x(99), -3);
            assert_eq!(scr.change_y(99), 5);
        }
        other => panic!("expected StyleChange, got {other:?}"),
    }
    assert!(tag.shape_records()[3].is_end());
}

fn assert_edge_records(tag: &ffdec_lib::flash::tags::define_shape_tag::DefineShapeTag) {
    match &tag.shape_records()[1] {
        ShapeRecord::Straight(ser) => {
            assert_eq!(ser.num_bits, 1);
            assert!(ser.general_line_flag);
            assert_eq!(ser.delta_x, 2);
            assert_eq!(ser.delta_y, -1);
            assert_eq!(ser.change_x(10), 12);
            assert_eq!(ser.change_y(10), 9);
        }
        other => panic!("expected Straight, got {other:?}"),
    }
    match &tag.shape_records()[2] {
        ShapeRecord::Curved(cer) => {
            assert_eq!(cer.num_bits, 0);
            assert_eq!(cer.control_delta_x, -1);
            assert_eq!(cer.control_delta_y, 1);
            assert_eq!(cer.anchor_delta_x, -2);
            assert_eq!(cer.anchor_delta_y, -2);
            assert_eq!(cer.change_x(10), 7);
        }
        other => panic!("expected Curved, got {other:?}"),
    }
}

fn assert_gradient_fill(fill: &FillStyle) {
    assert_eq!(fill.fill_style_type, FillStyle::LINEAR_GRADIENT);
    assert!(fill.in_shape3);
    match &fill.gradient {
        Some(FillGradient::Gradient(g)) => {
            assert_eq!(g.spread_mode, 1);
            assert_eq!(g.interpolation_mode, 1);
            assert_eq!(g.gradient_records.len(), 2);
            assert_eq!(g.gradient_records[0].color, Rgba::new(1, 2, 3, 4));
            assert_eq!(g.gradient_records[1].ratio, 255);
        }
        other => panic!("expected gradient, got {other:?}"),
    }
    assert_eq!(
        fill.gradient_matrix.clone().map(|m| m.translate_x),
        Some(10)
    );
}

#[test]
fn gradient_fill_and_line_style2_readers() {
    // Fill array (shape 4): one linear gradient.
    let mut bytes: Vec<u8> = vec![0x01, 0x10, 0x0a, 0xae, 0x80, 0x52];
    bytes.extend_from_slice(&[0, 1, 2, 3, 4]); // grad record 0
    bytes.extend_from_slice(&[255, 5, 6, 7, 8]); // grad record 1
    let mut stream = stream_for(bytes);
    let array = stream.read_fill_style_array(4).unwrap();
    assert_gradient_fill(&array.fill_styles[0]);

    // Line array (shape 4): one miter LINESTYLE2
    // with fill type.
    let mut bytes: Vec<u8> = vec![0x01, 0x14, 0x00, 0xaa, 0x06];
    bytes.extend_from_slice(&0x0280u16.to_le_bytes()); // miter 2.5
    bytes.push(0x00); // fill solid
    bytes.extend_from_slice(&[9, 9, 9, 9]);
    let mut stream = stream_for(bytes);
    match stream.read_line_style_array(4).unwrap() {
        LineStyleArray::V2(styles) => {
            assert_eq!(styles.len(), 1);
            let style = &styles[0];
            assert_eq!(style.width, 20);
            assert_eq!(style.start_cap_style, 2);
            assert_eq!(
                style.join_style,
                ffdec_lib::flash::types::line_style2::LineStyle2::MITER_JOIN
            );
            assert!(style.has_fill_flag);
            assert!(!style.no_h_scale_flag);
            assert!(style.no_v_scale_flag);
            assert_eq!(style.miter_limit_factor, 2.5);
            assert_eq!(style.end_cap_style, 2);
            let fill_type = style.fill_type.clone().unwrap();
            assert_eq!(fill_type.color, Some(Rgba::new(9, 9, 9, 9)));
        }
        LineStyleArray::V1(_) => panic!("expected V2 line styles"),
    }
}

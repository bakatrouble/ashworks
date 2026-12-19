// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-29 tests: DefineShape2 + DefineShape3.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::rgba::Rgba;
use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[expect(clippy::unwrap_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> ffdec_lib::flash::tags::tag_stub::TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

/// Shared record bytes from the DefineShape test
/// (move + straight + curved + end).
const RECORDS: [u8; 7] = [0x04, 0x9a, 0xb8, 0xd7, 0x83, 0x68, 0x00];

#[test]
fn define_shape2_rgb_styles() {
    // Shape 2 reads RGB colors like shape 1 here.
    let mut payload: Vec<u8> = vec![
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x01, 0x14, 0x00, 0x00,
        0x00, 0xff, 0x11,
    ];
    payload.extend_from_slice(&RECORDS);
    match resolve_tag(&stub_for(22, &payload)) {
        ResolvedTag::DefineShape2(tag) => {
            assert_eq!(tag.shape_id, 12);
            assert_eq!(
                tag.shapes.fill_styles.fill_styles[0].color,
                Some(Rgba::new(255, 0, 0, 255))
            );
            assert_eq!(tag.shape_records().len(), 4);
            assert!(tag.shape_records()[3].is_end());
            assert_eq!(tag.shapes.num_fill_bits, 1);
        }
        other => panic!("expected DefineShape2, got {other:?}"),
    }
}

#[test]
fn define_shape3_rgba_styles() {
    // Shape 3 reads RGBA solid + line colors.
    let mut payload: Vec<u8> = vec![
        0x0d, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x80, 0x01, 0x14, 0x00,
        0x00, 0x00, 0xff, 0xff, 0x11,
    ];
    payload.extend_from_slice(&RECORDS);
    match resolve_tag(&stub_for(32, &payload)) {
        ResolvedTag::DefineShape3(tag) => {
            assert_eq!(tag.shape_id, 13);
            assert_eq!(
                tag.shapes.fill_styles.fill_styles[0].color,
                Some(Rgba::new(255, 0, 0, 128))
            );
            assert!(tag.shapes.fill_styles.fill_styles[0].in_shape3);
            match &tag.shapes.line_styles {
                LineStyleArray::V1(styles) => {
                    assert_eq!(styles[0].color, Some(Rgba::new(0, 0, 255, 255)));
                }
                LineStyleArray::V2(_) => panic!("expected V1 line styles"),
            }
            match &tag.shape_records()[0] {
                ShapeRecord::StyleChange(scr) => {
                    assert_eq!(scr.move_delta_x, -3);
                }
                other => panic!("expected StyleChange, got {other:?}"),
            }
        }
        other => panic!("expected DefineShape3, got {other:?}"),
    }
}

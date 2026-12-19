// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-30 tests: DefineShape4.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::types::rgba::Rgba;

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

#[test]
fn define_shape4_edge_bounds_and_flags() {
    // shapeId 14, bounds RECT, edgeBounds RECT,
    // reserved 5 + winding/non-scaling/scaling
    // bits (0x2D), solid RGBA fill, LINESTYLE2
    // miter with fill, records.
    let mut payload: Vec<u8> = vec![
        0x0e, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x28, 0x45, 0xf1, 0x80, 0x2d, 0x01, 0x00, 0xff, 0x00,
        0x00, 0x80, 0x01, 0x14, 0x00, 0xaa, 0x06,
    ];
    payload.extend_from_slice(&0x0280u16.to_le_bytes()); // miter 2.5
    payload.extend_from_slice(&[0x00, 9, 9, 9, 9]); // fillType solid RGBA
    payload.extend_from_slice(&[0x11, 0x04, 0x9a, 0xb8, 0xd7, 0x83, 0x68, 0x00]);
    match resolve_tag(&stub_for(83, &payload)) {
        ResolvedTag::DefineShape4(tag) => {
            assert_eq!(tag.shape_id, 14);
            assert_eq!(tag.edge_bounds.nbits, 5);
            assert_eq!(tag.reserved, 5);
            assert!(tag.uses_fill_winding_rule);
            assert!(!tag.uses_non_scaling_strokes);
            assert!(tag.uses_scaling_strokes);
            assert_eq!(tag.get_winding_rule(), 1);
            assert_eq!(
                tag.shapes.fill_styles.fill_styles[0].color,
                Some(Rgba::new(255, 0, 0, 128))
            );
            match &tag.shapes.line_styles {
                LineStyleArray::V2(styles) => {
                    assert_eq!(styles.len(), 1);
                    assert_eq!(styles[0].miter_limit_factor, 2.5);
                    assert!(styles[0].fill_type.is_some());
                }
                LineStyleArray::V1(_) => panic!("expected V2 line styles"),
            }
            assert_eq!(tag.shape_records().len(), 4);
        }
        other => panic!("expected DefineShape4, got {other:?}"),
    }
}

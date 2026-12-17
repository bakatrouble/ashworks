// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-31 tests: DefineMorphShape + DefineMorphShape2.

use std::rc::Rc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::morph_fill_style::MorphFillStyle;
use ffdec_lib::flash::types::morph_line_style_array::MorphLineStyleArray;
use ffdec_lib::flash::types::rgba::Rgba;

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
    if payload.len() < 63 {
        bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    } else {
        bytes.extend_from_slice(&tag_header_word(id, 0x3f));
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    bytes.extend_from_slice(payload);
    let data: Rc<[u8]> = Rc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

const RECT_BYTES: [u8; 4] = [0x28, 0x45, 0xf1, 0x80];

#[test]
fn define_morph_shape_seek_edges() {
    // characterId 15, bounds x2, offset 25,
    // one solid morph fill, one V1 morph line,
    // start edges (end only), end edges (end only)
    // reached via seek.
    let mut payload: Vec<u8> = vec![0x0f, 0x00];
    payload.extend_from_slice(&RECT_BYTES);
    payload.extend_from_slice(&RECT_BYTES);
    payload.extend_from_slice(&25u32.to_le_bytes());
    // morph fills: count 1, solid, start/end RGBA
    payload.extend_from_slice(&[0x01, 0x00, 10, 20, 30, 40, 50, 60, 70, 80]);
    // morph lines V1: count 1, widths 20/30, colors
    payload.extend_from_slice(&[0x01, 0x14, 0x00, 0x1e, 0x00, 1, 2, 3, 4, 5, 6, 7, 8]);
    // start edges: numBits 1/1 + end record
    payload.extend_from_slice(&[0x11, 0x00]);
    // end edges at seek target
    payload.extend_from_slice(&[0x11, 0x00]);
    match resolve_tag(&stub_for(46, &payload)) {
        ResolvedTag::DefineMorphShape(tag) => assert_morph1_fields(&tag),
        other => panic!("expected DefineMorphShape, got {other:?}"),
    }
}

fn assert_morph1_fields(tag: &ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag) {
    assert_morph1_core(tag);
    assert_morph1_edges(tag);
}

fn assert_morph1_core(tag: &ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag) {
    assert_eq!(tag.character_id, 15);
    assert_eq!(tag.start_bounds.nbits, 5);
    assert_eq!(tag.end_bounds.x_min, 1);
    assert_eq!(tag.morph_fill_styles.fill_styles.len(), 1);
    let fill = &tag.morph_fill_styles.fill_styles[0];
    assert_eq!(fill.fill_style_type, MorphFillStyle::SOLID);
    assert_eq!(fill.start_color, Some(Rgba::new(10, 20, 30, 40)));
    assert_eq!(fill.end_color, Some(Rgba::new(50, 60, 70, 80)));
    match &tag.morph_line_styles {
        MorphLineStyleArray::V1(styles) => {
            assert_eq!(styles.len(), 1);
            assert_eq!(styles[0].start_width, 20);
            assert_eq!(styles[0].end_width, 30);
            assert_eq!(styles[0].end_color, Rgba::new(5, 6, 7, 8));
        }
        MorphLineStyleArray::V2(_) => panic!("expected V1 morph lines"),
    }
}

fn assert_morph1_edges(tag: &ffdec_lib::flash::tags::define_morph_shape_tag::DefineMorphShapeTag) {
    assert_eq!(tag.start_edges.shape_records.len(), 1);
    assert!(tag.start_edges.shape_records[0].is_end());
    assert_eq!(tag.end_edges.num_fill_bits, 1);
    assert_eq!(tag.end_edges.shape_records.len(), 1);
}

#[test]
fn define_morph_shape2_header_and_v2_lines() {
    // characterId 16, bounds x4, reserved/flags
    // byte 0x03, offset 30, fills, V2 morph line
    // with miter + morph fill, edges.
    let mut payload: Vec<u8> = vec![0x10, 0x00];
    for _ in 0..4 {
        payload.extend_from_slice(&RECT_BYTES);
    }
    payload.push(0x03);
    payload.extend_from_slice(&30u32.to_le_bytes());
    payload.extend_from_slice(&[0x01, 0x00, 10, 20, 30, 40, 50, 60, 70, 80]);
    // V2 line: count, widths, AA 06 flags, miter, fill
    payload.extend_from_slice(&[0x01, 0x14, 0x00, 0x1e, 0x00, 0xaa, 0x06]);
    payload.extend_from_slice(&0x0280u16.to_le_bytes());
    payload.extend_from_slice(&[0x00, 1, 1, 1, 1, 2, 2, 2, 2]);
    payload.extend_from_slice(&[0x11, 0x00]);
    payload.extend_from_slice(&[0x11, 0x00]);
    match resolve_tag(&stub_for(84, &payload)) {
        ResolvedTag::DefineMorphShape2(tag) => assert_morph2_fields(&tag),
        other => panic!("expected DefineMorphShape2, got {other:?}"),
    }
}

fn assert_morph2_fields(
    tag: &ffdec_lib::flash::tags::define_morph_shape2_tag::DefineMorphShape2Tag,
) {
    assert_eq!(tag.character_id, 16);
    assert_eq!(tag.start_edge_bounds.nbits, 5);
    assert_eq!(tag.end_edge_bounds.x_min, 1);
    assert_eq!(tag.reserved, 0);
    assert!(tag.uses_non_scaling_strokes);
    assert!(tag.uses_scaling_strokes);
    match &tag.morph_line_styles {
        MorphLineStyleArray::V2(styles) => {
            assert_eq!(styles.len(), 1);
            assert_eq!(styles[0].start_width, 20);
            assert_eq!(styles[0].end_width, 30);
            assert_eq!(styles[0].miter_limit_factor, 2.5);
            assert!(styles[0].fill_type.is_some());
        }
        MorphLineStyleArray::V1(_) => panic!("expected V2 morph lines"),
    }
    assert_eq!(tag.end_edges.shape_records.len(), 1);
}

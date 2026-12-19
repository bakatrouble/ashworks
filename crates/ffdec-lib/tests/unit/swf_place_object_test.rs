// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-20 tests: MATRIX + PlaceObject,
//! EnableDebugger2.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::depth_tag::DepthTag;
use ffdec_lib::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::matrix::Matrix;
use ffdec_lib::flash::types::rect::Rect;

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
fn place_object_translate_only_matrix() {
    // characterId 9, depth 3; MATRIX: no scale, no
    // rotate, NTranslateBits 5, tx 10, ty -3
    // packed MSB-first = 0A AE 80.
    let payload = [0x09, 0x00, 0x03, 0x00, 0x0a, 0xae, 0x80];
    match resolve_tag(&stub_for(4, &payload)) {
        ResolvedTag::PlaceObject(mut tag) => {
            assert_eq!(tag.character_id, 9);
            assert_eq!(tag.get_depth(), 3);
            assert!(tag.color_transform.is_none());
            assert_translate_matrix(tag.get_matrix().unwrap());
            assert_eq!(tag.get_place_object_num(), 1);
            assert_eq!(tag.get_clip_depth(), -1);
            assert_eq!(tag.get_blend_mode(), 0);
            assert!(tag.is_visible());
            assert_eq!(tag.get_instance_name(), None);
            let mut needed: HashSet<i32> = HashSet::new();
            tag.get_needed_characters(&mut needed);
            assert_eq!(needed, HashSet::from([9]));
            tag.set_depth(4);
            assert_eq!(tag.depth, 4);
        }
        other => panic!("expected PlaceObject, got {other:?}"),
    }
}

#[test]
fn place_object_scale_rotate_and_cxform_tail() {
    // MATRIX: scale (2 bits: 1, -2), rotate (1 bit:
    // 1, 0), translate (3 bits: -4, 3) = 89 A1 87
    // 18; then CXFORM tail CF A0 73.
    let payload = [
        0x09, 0x00, 0x03, 0x00, 0x89, 0xa1, 0x87, 0x18, 0xcf, 0xa0, 0x73,
    ];
    match resolve_tag(&stub_for(4, &payload)) {
        ResolvedTag::PlaceObject(tag) => {
            let m = tag.get_matrix().unwrap();
            assert!(m.has_scale);
            assert_eq!(m.n_scale_bits, 2);
            assert_eq!(m.get_scale_x_float(), 1.0 / 65536.0);
            assert_eq!(m.get_scale_y_float(), -2.0 / 65536.0);
            assert!(m.has_rotate);
            assert_eq!(m.n_rotate_bits, 1);
            assert_eq!(m.translate_x, -4);
            assert_eq!(m.translate_y, 3);
            let cx = tag.color_transform.clone().unwrap();
            assert_eq!(cx.red_mult_term, -1);
        }
        other => panic!("expected PlaceObject, got {other:?}"),
    }
}

#[test]
fn matrix_defaults_and_apply_rect() {
    let m = Matrix::default();
    assert!(m.is_empty());
    assert_eq!(m.get_scale_x_float(), 1.0);
    assert_eq!(m.get_scale_x_integer(), 65536);
    assert_eq!(m.get_rotate_skew0_integer(), 0);
    let rect = Rect {
        nbits: 5,
        x_min: 0,
        x_max: 10,
        y_min: 0,
        y_max: 20,
    };
    let applied = m.apply_rect(&rect);
    assert_eq!(applied.x_min, 0);
    assert_eq!(applied.x_max, 10);
    assert_eq!(applied.y_min, 0);
    assert_eq!(applied.y_max, 20);
}

#[test]
fn enable_debugger2_guarded_reads() {
    let mut payload: Vec<u8> = vec![0x34, 0x12];
    payload.extend_from_slice(b"hashstr\0");
    match resolve_tag(&stub_for(64, &payload)) {
        ResolvedTag::EnableDebugger2(tag) => {
            assert_eq!(tag.reserved, 0x1234);
            assert_eq!(tag.password_hash.as_deref(), Some("hashstr"));
        }
        other => panic!("expected EnableDebugger2, got {other:?}"),
    }
    match resolve_tag(&stub_for(64, &[])) {
        ResolvedTag::EnableDebugger2(tag) => {
            assert_eq!(tag.reserved, 0);
            assert!(tag.password_hash.is_none());
        }
        other => panic!("expected EnableDebugger2 empty, got {other:?}"),
    }
}

fn assert_translate_matrix(m: &Matrix) {
    assert!(!m.has_scale);
    assert!(!m.has_rotate);
    assert_eq!(m.n_translate_bits, 5);
    assert_eq!(m.translate_x, 10);
    assert_eq!(m.translate_y, -3);
    assert_eq!(m.apply_point((5, 7)), (15, 4));
}

#[test]
fn matrix_display_uses_java_float_formatting() {
    let plain = Matrix::default();
    assert_eq!(
        plain.to_string(),
        "[MATRIX scale:1.0,1.0 rotate:0.0,0.0 translate:0,0]"
    );
    let tiny = Matrix {
        has_scale: true,
        scale_x: 1.0 / 65536.0,
        ..Matrix::default()
    };
    assert_eq!(
        tiny.to_string(),
        "[MATRIX scale:1.5258789E-5,0.0 rotate:0.0,0.0 translate:0,0]"
    );
}

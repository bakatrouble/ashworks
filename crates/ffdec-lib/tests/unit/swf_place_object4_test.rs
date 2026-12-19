// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-25 tests: PlaceObject4.

use std::sync::Arc;

use ffdec_lib::flash::amf::amf3::Amf3Value as Amf3EnumValue;
use ffdec_lib::flash::importers::amf::amf3::ImportedValue;
use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;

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
fn place_object4_amf_tail_read_as_amf3_object() {
    // flags1 0x02 (character), flags2 0x00, depth 3,
    // character 9, trailing AMF3 string "x"
    // (marker 0x06, U29VR length-1 header 0x03, 'x').
    let payload = [0x02, 0x00, 0x03, 0x00, 0x09, 0x00, 0x06, 0x03, b'x'];
    match resolve_tag(&stub_for(94, &payload)) {
        ResolvedTag::PlaceObject4(tag) => {
            assert_eq!(tag.get_place_object_num(), 4);
            assert_eq!(tag.depth, 3);
            assert_eq!(tag.get_character_id(), 9);
            let amf = tag.get_amf_data().clone().unwrap();
            assert_eq!(
                amf.get_value(),
                ImportedValue::Amf(Amf3EnumValue::Str("x".to_string()))
            );
        }
        other => panic!("expected PlaceObject4, got {other:?}"),
    }

    // No trailing bytes -> no AMF data.
    let payload = [0x02, 0x00, 0x03, 0x00, 0x09, 0x00];
    match resolve_tag(&stub_for(94, &payload)) {
        ResolvedTag::PlaceObject4(tag) => {
            assert!(tag.get_amf_data().is_none());
        }
        other => panic!("expected PlaceObject4, got {other:?}"),
    }
}

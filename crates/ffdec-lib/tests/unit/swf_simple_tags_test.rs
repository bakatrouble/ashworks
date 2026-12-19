// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-14 tests: FreeCharacter, RemoveObject,
//! JPEGTables, SetBackgroundColor, Protect and the
//! empty tags (25/29/31) through resolution.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::depth_tag::DepthTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;
use ffdec_lib::flash::types::rgb::Rgb;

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
    let mut bytes: Vec<u8> = tag_header_word(id, i32::try_from(payload.len()).unwrap()).to_vec();
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn free_character_reads_id_and_remainder() {
    let stub = stub_for(3, &[0x34, 0x12, 0xaa, 0xbb]);
    match resolve_tag(&stub) {
        ResolvedTag::FreeCharacter(tag) => {
            assert_eq!(tag.character_id, 0x1234);
            assert_eq!(tag.get_name_properties()["chid"], "4660");
            let mut needed: HashSet<i32> = HashSet::new();
            tag.get_needed_characters(&mut needed);
            assert_eq!(needed, HashSet::from([0x1234]));
            let remaining = tag.tag.remaining_data.expect("remaining captured");
            assert_eq!(remaining.get_range_data(), vec![0xaa, 0xbb]);
        }
        other => panic!("expected FreeCharacter, got {other:?}"),
    }

    // Truncated payload falls back to the error stub.
    let stub = stub_for(3, &[0x01]);
    assert!(matches!(resolve_tag(&stub), ResolvedTag::Error(_)));
}

#[test]
fn remove_object_reads_id_depth_and_traits() {
    let stub = stub_for(5, &[0x01, 0x00, 0x02, 0x00]);
    match resolve_tag(&stub) {
        ResolvedTag::RemoveObject(mut tag) => {
            assert_eq!(tag.character_id, 1);
            assert_eq!(tag.depth, 2);
            assert_eq!(tag.get_depth(), 2);
            tag.set_depth(7);
            assert_eq!(tag.depth, 7);
            tag.set_character_id(9);
            assert_eq!(tag.get_character_id(), 9);
            tag.set_depth(2);
            tag.set_character_id(1);
            let props = tag.get_name_properties();
            assert_eq!(props["chid"], "1");
            assert_eq!(props["dpt"], "2");
            assert_eq!(tag.get_export_file_name(), "RemoveObject_1_2");
            let mut needed: HashSet<i32> = HashSet::new();
            tag.get_needed_characters(&mut needed);
            assert_eq!(needed, HashSet::from([1]));
        }
        other => panic!("expected RemoveObject, got {other:?}"),
    }
}

#[test]
fn jpeg_tables_captures_all_payload() {
    let stub = stub_for(8, &[0xff, 0xd8, 0xff, 0xd9]);
    match resolve_tag(&stub) {
        ResolvedTag::JpegTables(tag) => {
            assert_eq!(tag.jpeg_data.get_range_data(), vec![0xff, 0xd8, 0xff, 0xd9]);
            assert_eq!(tag.get_data(), vec![0xff, 0xd8, 0xff, 0xd9]);
            assert!(tag.tag.remaining_data.is_none());
        }
        other => panic!("expected JpegTables, got {other:?}"),
    }
}

#[test]
fn set_background_color_reads_rgb() {
    let stub = stub_for(9, &[255, 0, 128]);
    match resolve_tag(&stub) {
        ResolvedTag::SetBackgroundColor(tag) => {
            assert_eq!(tag.background_color, Rgb::new(255, 0, 128));
            assert_eq!(tag.background_color.to_hex_rgb(), "#ff0080");
            assert_eq!(tag.background_color.to_int(), Rgb::to_int_rgb(255, 0, 128));
            assert_eq!(Rgb::to_int_rgb(255, 0, 128), -65_408);
        }
        other => panic!("expected SetBackgroundColor, got {other:?}"),
    }
}

#[test]
fn protect_tag_guarded_reads() {
    let stub = stub_for(24, &[0x05, 0x00, b's', b'e', b'c', 0x00]);
    match resolve_tag(&stub) {
        ResolvedTag::Protect(tag) => {
            assert_eq!(tag.reserved, 5);
            assert_eq!(tag.password_hash, "sec");
        }
        other => panic!("expected Protect, got {other:?}"),
    }

    let stub = stub_for(24, &[]);
    match resolve_tag(&stub) {
        ResolvedTag::Protect(tag) => {
            assert_eq!(tag.reserved, 0);
            assert_eq!(tag.password_hash, "");
        }
        other => panic!("expected Protect, got {other:?}"),
    }
}

#[test]
fn empty_tags_resolve_by_id() {
    let stub = stub_for(25, &[]);
    assert!(matches!(
        resolve_tag(&stub),
        ResolvedTag::PathsArePostScript(_)
    ));
    assert_eq!(
        resolve_tag(&stub).tag().get_tag_name(),
        "PathsArePostScript"
    );

    let stub = stub_for(29, &[]);
    assert!(matches!(resolve_tag(&stub), ResolvedTag::SyncFrame(_)));

    let stub = stub_for(31, &[1, 2]);
    match resolve_tag(&stub) {
        ResolvedTag::FreeAll(tag) => {
            assert_eq!(tag.tag.get_tag_name(), "FreeAll");
            let remaining = tag.tag.remaining_data.expect("remaining captured");
            assert_eq!(remaining.get_range_data(), vec![1, 2]);
        }
        other => panic!("expected FreeAll, got {other:?}"),
    }
}

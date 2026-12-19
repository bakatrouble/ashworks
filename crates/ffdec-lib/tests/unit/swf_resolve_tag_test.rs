// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-13 tests: End/ShowFrame/Unknown
//! resolution, remainder capture, nested tag ids.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::end_tag::EndTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::show_frame_tag::ShowFrameTag;
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;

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
fn resolve_show_frame_empty_payload() {
    let stub = stub_for(1, &[]);
    match resolve_tag(&stub) {
        ResolvedTag::ShowFrame(tag) => {
            assert_eq!(tag.tag.get_tag_name(), "ShowFrame");
            assert_eq!(tag.tag.id, ShowFrameTag::ID);
            assert!(tag.tag.remaining_data.is_none());
            assert_eq!(tag.tag.get_original_data_length(), 0);
        }
        other => panic!("expected ShowFrame, got {other:?}"),
    }
}

#[test]
fn resolve_end_captures_remaining_payload() {
    let stub = stub_for(0, &[9, 9, 9]);
    match resolve_tag(&stub) {
        ResolvedTag::End(tag) => {
            assert_eq!(tag.tag.get_tag_name(), "End");
            assert_eq!(tag.tag.id, EndTag::ID);
            let remaining = tag.tag.remaining_data.as_ref().expect("remaining captured");
            assert_eq!(remaining.get_range_data(), vec![9, 9, 9]);
            assert_eq!(tag.tag.get_original_data(), Some(vec![9, 9, 9]));
        }
        other => panic!("expected End, got {other:?}"),
    }
}

#[test]
fn resolve_unknown_captures_payload_as_unknown_data() {
    // Id 1000 (GFX ExporterInfo) is not ported yet -> Unknown fallback.
    let stub = stub_for(1000, &[5, 6]);
    match resolve_tag(&stub) {
        ResolvedTag::Unknown(tag) => {
            assert_eq!(tag.tag.get_tag_name(), "Unknown");
            assert_eq!(tag.tag.id, 1000);
            assert_eq!(tag.get_data(), vec![5, 6]);
            assert!(tag.tag.remaining_data.is_none());
            assert_eq!(tag.get_name(), "Unknown (tid: 1000)");
        }
        other => panic!("expected Unknown, got {other:?}"),
    }
}

#[test]
fn show_frame_nested_tag_type_ids() {
    assert!(ShowFrameTag::is_nested_tag_type(94));
    assert!(ShowFrameTag::is_nested_tag_type(4));
    assert!(ShowFrameTag::is_nested_tag_type(43));
    assert!(!ShowFrameTag::is_nested_tag_type(0));
    assert!(!ShowFrameTag::is_nested_tag_type(1));
    assert!(!ShowFrameTag::is_nested_tag_type(82));
    assert_eq!(ShowFrameTag::NESTED_TAG_TYPE_IDS.len(), 16);

    let fresh_end = EndTag::new();
    assert!(fresh_end.tag.is_modified());
    assert_eq!(fresh_end.tag.get_tag_name(), "End");
    let fresh_show = ShowFrameTag::new();
    assert_eq!(fresh_show.tag.get_tag_name(), "ShowFrame");
}

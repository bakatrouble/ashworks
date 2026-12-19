// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-36 tests: DefineSprite nested tags.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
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
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_sprite_nested_tags() {
    // spriteId 20, frameCount 3; nested ShowFrame,
    // FrameLabel "abc" anchor 1, End.
    let mut payload: Vec<u8> = vec![0x14, 0x00, 0x03, 0x00];
    payload.extend_from_slice(&[0x40, 0x00]); // ShowFrame
    payload.extend_from_slice(&tag_header_word(43, 5));
    payload.extend_from_slice(b"abc\0\x01");
    payload.extend_from_slice(&[0x00, 0x00]); // End
    match resolve_tag(&stub_for(39, &payload)) {
        ResolvedTag::DefineSprite(tag) => {
            assert_eq!(tag.sprite_id, 20);
            assert_eq!(tag.frame_count, 3);
            assert!(tag.has_end_tag);
            assert_eq!(tag.sub_tags.len(), 2);
            match &tag.sub_tags[0] {
                ResolvedTag::ShowFrame(_) => {}
                other => panic!("expected ShowFrame, got {other:?}"),
            }
            match &tag.sub_tags[1] {
                ResolvedTag::FrameLabel(label) => {
                    assert_eq!(label.name, "abc");
                }
                other => panic!("expected FrameLabel, got {other:?}"),
            }
        }
        other => panic!("expected DefineSprite, got {other:?}"),
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Serialization round-trip gaps (FLEX-218
//! tags2 slice 5): tags whose `getData` writers
//! landed with the tags lane but had no
//! parse -> serialize -> parse stability test —
//! EnableDebugger, PathsArePostScript/SyncFrame/
//! FreeAll, SoundStreamHead, DefineVideoStream,
//! DefineFontInfo2, DefineShape2/3,
//! DefineMorphShape2, DefineText2,
//! DefineTextFormat, DefineFont2/3, and the
//! conditional DefineButtonSound layout.
//! Payloads reuse the reader-test layouts.

use std::rc::Rc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag_with_version};
use ffdec_lib::flash::tags::tag_stub::{TagStub, read_tag_stub};

#[allow(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
#[allow(clippy::expect_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    if payload.len() < 63 {
        let word = (id << 6) | i32::try_from(payload.len()).unwrap_or(63);
        bytes.push(u8::try_from(word & 0xff).unwrap());
        bytes.push(u8::try_from((word >> 8) & 0xff).unwrap());
    } else {
        let word = (id << 6) | 63;
        bytes.push(u8::try_from(word & 0xff).unwrap());
        bytes.push(u8::try_from((word >> 8) & 0xff).unwrap());
        bytes.extend_from_slice(
            &u32::try_from(payload.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
    }
    bytes.extend_from_slice(payload);
    let data: Rc<[u8]> = Rc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).expect("stub header")
}

fn resolve(id: i32, payload: &[u8], version: i32) -> ResolvedTag {
    let tag = resolve_tag_with_version(&stub_for(id, payload), Some(version));
    assert!(
        !matches!(tag, ResolvedTag::Error(_)),
        "tag id {id} failed to resolve from {payload:02x?}"
    );
    tag
}

#[allow(
    clippy::expect_used,
    reason = "round-trip serialization is infallible by construction"
)]
fn assert_round_trip(id: i32, payload: &[u8], version: i32) -> (ResolvedTag, Vec<u8>) {
    let tag = resolve(id, payload, version);
    let bytes1 = tag.get_data_bytes(version).expect("first serialization");
    let tag2 = resolve(id, &bytes1, version);
    let bytes2 = tag2.get_data_bytes(version).expect("second serialization");
    assert_eq!(
        bytes1, bytes2,
        "tag id {id} serialization not stable:\nfirst  {bytes1:02x?}\nsecond {bytes2:02x?}"
    );
    (tag, bytes1)
}

fn assert_exact(id: i32, payload: &[u8], version: i32) -> ResolvedTag {
    let (tag, bytes) = assert_round_trip(id, payload, version);
    assert_eq!(
        bytes, payload,
        "tag id {id} first serialization must be byte-exact"
    );
    tag
}

#[test]
fn simple_empty_and_debugger_round_trip() {
    // EnableDebugger (58): reserved UI16 + hash.
    let mut payload: Vec<u8> = vec![0x05, 0x00];
    payload.extend_from_slice(b"hash\0");
    let tag = assert_exact(58, &payload, 10);
    match tag {
        ResolvedTag::EnableDebugger(t) => assert_eq!(t.password_hash.as_deref(), Some("hash")),
        other => panic!("expected EnableDebugger, got {other:?}"),
    }
    assert_round_trip(58, &[0, 0], 10);
    // Empty-body tags (Java getData writes nothing).
    assert_exact(25, &[], 10); // PathsArePostScript
    assert_exact(29, &[], 10); // SyncFrame
    assert_exact(31, &[], 10); // FreeAll
}

#[test]
fn sound_head_video_and_fontinfo2_round_trip() {
    // SoundStreamHead (18): MP3 fields + latency.
    let mut payload: Vec<u8> = vec![0x06, 0x2e];
    payload.extend_from_slice(&44100u16.to_le_bytes());
    payload.extend_from_slice(&(-5i16).to_le_bytes());
    let tag = assert_exact(18, &payload, 10);
    match tag {
        ResolvedTag::SoundStreamHead(t) => {
            assert_eq!(t.fields.stream_sound_sample_count, 44100);
            assert_eq!(t.fields.latency_seek, -5);
        }
        other => panic!("expected SoundStreamHead, got {other:?}"),
    }
    // DefineVideoStream (60).
    let mut payload: Vec<u8> = Vec::new();
    for value in [3u16, 10, 320, 240] {
        payload.extend_from_slice(&value.to_le_bytes());
    }
    payload.push(0x09);
    payload.push(4);
    let tag = assert_exact(60, &payload, 10);
    match tag {
        ResolvedTag::DefineVideoStream(t) => assert_eq!(t.codec_id, 4),
        other => panic!("expected DefineVideoStream, got {other:?}"),
    }
    // DefineFontInfo2 (62): wide codes.
    let mut payload: Vec<u8> = vec![0x05, 0x00, 1, b'F', 0x2b, 7];
    payload.extend_from_slice(&65u16.to_le_bytes());
    payload.extend_from_slice(&66u16.to_le_bytes());
    let tag = assert_exact(62, &payload, 10);
    match tag {
        ResolvedTag::DefineFontInfo2(t) => assert_eq!(t.code_table, vec![65, 66]),
        other => panic!("expected DefineFontInfo2, got {other:?}"),
    }
}

#[test]
fn shape2_shape3_morph2_round_trip() {
    const RECORDS: [u8; 7] = [0x04, 0x9a, 0xb8, 0xd7, 0x83, 0x68, 0x00];
    // DefineShape2 (22), RGB styles.
    let mut payload: Vec<u8> = vec![
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x01, 0x14, 0x00, 0x00,
        0x00, 0xff, 0x11,
    ];
    payload.extend_from_slice(&RECORDS);
    let tag = assert_round_trip(22, &payload, 10).0;
    match tag {
        ResolvedTag::DefineShape2(t) => assert_eq!(t.shape_id, 12),
        other => panic!("expected DefineShape2, got {other:?}"),
    }
    // DefineShape3 (32), RGBA styles.
    let mut payload: Vec<u8> = vec![
        0x0d, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x80, 0x01, 0x14, 0x00,
        0x00, 0x00, 0xff, 0xff, 0x11,
    ];
    payload.extend_from_slice(&RECORDS);
    let tag = assert_round_trip(32, &payload, 10).0;
    match tag {
        ResolvedTag::DefineShape3(t) => assert_eq!(t.shape_id, 13),
        other => panic!("expected DefineShape3, got {other:?}"),
    }
    // DefineMorphShape2 (84).
    let mut payload: Vec<u8> = vec![0x10, 0x00];
    for _ in 0..4 {
        payload.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    }
    payload.push(0x03);
    payload.extend_from_slice(&30u32.to_le_bytes());
    payload.extend_from_slice(&[0x01, 0x00, 10, 20, 30, 40, 50, 60, 70, 80]);
    payload.extend_from_slice(&[0x01, 0x14, 0x00, 0x1e, 0x00, 0xaa, 0x06]);
    payload.extend_from_slice(&0x0280u16.to_le_bytes());
    payload.extend_from_slice(&[0x00, 1, 1, 1, 1, 2, 2, 2, 2]);
    payload.extend_from_slice(&[0x11, 0x00]);
    payload.extend_from_slice(&[0x11, 0x00]);
    let tag = assert_round_trip(84, &payload, 10).0;
    match tag {
        ResolvedTag::DefineMorphShape2(t) => assert_eq!(t.character_id, 16),
        other => panic!("expected DefineMorphShape2, got {other:?}"),
    }
}

#[test]
fn text2_text_format_round_trip() {
    // DefineText2 (33), RGBA record.
    let payload = [
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x0a, 0xae, 0x80, 0x05, 0x08, 0x8d, 0x09, 0x00, 0xff,
        0x00, 0x00, 0x80, 0xfb, 0xff, 0x64, 0x00, 0x02, 0x18, 0x51, 0x3f, 0x80, 0x00,
    ];
    let tag = assert_round_trip(33, &payload, 10).0;
    match tag {
        ResolvedTag::DefineText2(t) => assert_eq!(t.character_id, 12),
        other => panic!("expected DefineText2, got {other:?}"),
    }
    // DefineTextFormat (42).
    let mut payload: Vec<u8> = vec![0x06, 0x00, 0x28, 0x45, 0xf1, 0x80];
    payload.extend_from_slice(&[
        0x81, 0x0c, 0x00, 0x02, 0x48, 0x00, 0x69, 0x00, 0x83, 0xff, 0x00, 0x80, 0x40, 0x00,
    ]);
    let tag = assert_round_trip(42, &payload, 10).0;
    match tag {
        ResolvedTag::DefineTextFormat(t) => assert_eq!(t.records.len(), 3),
        other => panic!("expected DefineTextFormat, got {other:?}"),
    }
}

fn font23_payload() -> Vec<u8> {
    let mut payload: Vec<u8> = vec![
        0x06, 0x00, 0x83, 0x01, 0x01, b'F', 0x01, 0x00, 0x04, 0x00, 0x06, 0x00,
    ];
    payload.extend_from_slice(&[0x11, 0x00]);
    payload.push(65);
    payload.extend_from_slice(&800u16.to_le_bytes());
    payload.extend_from_slice(&200u16.to_le_bytes());
    payload.extend_from_slice(&(-10i16).to_le_bytes());
    payload.extend_from_slice(&500u16.to_le_bytes());
    payload.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&[65, 66]);
    payload.extend_from_slice(&(-5i16).to_le_bytes());
    payload
}

#[test]
fn font2_font3_round_trip() {
    let payload = font23_payload();
    // DefineFont2 (48): kerning gated on layout.
    let tag = assert_round_trip(48, &payload, 10).0;
    match tag {
        ResolvedTag::DefineFont2(t) => assert_eq!(t.font_kerning_table.len(), 1),
        other => panic!("expected DefineFont2, got {other:?}"),
    }
    // DefineFont3 (75): unconditional kerning.
    let tag = assert_round_trip(75, &payload, 10).0;
    match tag {
        ResolvedTag::DefineFont3(t) => assert_eq!(t.font_kerning_table.len(), 1),
        other => panic!("expected DefineFont3, got {other:?}"),
    }
}

#[test]
fn button_sound_conditional_round_trip() {
    // DefineButtonSound (17) with present infos
    // (reader-test layout from swf_button_tags).
    let mut payload: Vec<u8> = vec![0x05, 0x00, 0x00, 0x00, 0x07, 0x00, 0x15];
    payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
    payload.extend_from_slice(&9u16.to_le_bytes());
    payload.extend_from_slice(&[0x00, 0x00, 0x0b, 0x00, 0x00]);
    let (tag, bytes) = assert_round_trip(17, &payload, 10);
    assert_eq!(
        bytes, payload,
        "conditional SOUNDINFO layout must be byte-exact"
    );
    match tag {
        ResolvedTag::DefineButtonSound(t) => assert_eq!(t.button_id, 5),
        other => panic!("expected DefineButtonSound, got {other:?}"),
    }
}

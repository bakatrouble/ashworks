// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tag-serialization lane (FLEX-157, lane=tags):
//! per-family round trips — resolve a tag from
//! crafted payload bytes, serialize with
//! `get_data_bytes`, re-resolve, and require the
//! second serialization to be byte-identical
//! (parse -> serialize -> parse lossless). Fixed
//! layout families additionally require the first
//! serialization to equal the crafted payload.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag_with_version};
use ffdec_lib::flash::tags::tag_stub::{TagStub, read_tag_stub};

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
#[expect(clippy::expect_used, reason = "test helper builds in-memory tag bytes")]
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
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).expect("stub header")
}

fn resolve(id: i32, payload: &[u8], version: i32) -> ResolvedTag {
    let stub = stub_for(id, payload);
    let tag = resolve_tag_with_version(&stub, Some(version));
    assert!(
        !matches!(tag, ResolvedTag::Error(_)),
        "tag id {id} failed to resolve from {payload:02x?}"
    );
    tag
}

/// Parse -> serialize -> parse -> serialize must
/// be stable; returns (first tag, first bytes).
#[expect(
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
        "tag id {id} first serialization differs from crafted payload"
    );
    tag
}

#[test]
fn simple_family_round_trip_exact() {
    // SetBackgroundColor (9): RGB.
    let tag = assert_exact(9, &[10, 20, 30], 10);
    match tag {
        ResolvedTag::SetBackgroundColor(t) => assert_eq!(t.background_color.red, 10),
        other => panic!("expected SetBackgroundColor, got {other:?}"),
    }
    // FrameLabel (43) with named anchor.
    assert_exact(43, b"lbl\0\x01", 10);
    // FrameLabel without anchor byte.
    assert_exact(43, b"lbl\0", 10);
    // ScriptLimits (65).
    assert_exact(65, &[0x2a, 0x00, 0x0f, 0x00], 10);
    // RemoveObject (5) / RemoveObject2 (28) / FreeCharacter (3).
    assert_exact(5, &[1, 0, 2, 0], 10);
    assert_exact(28, &[7, 0], 10);
    assert_exact(3, &[0x34, 0x12], 10);
    // FreeCharacter trailing remainder rides along.
    assert_exact(3, &[0x34, 0x12, 0xaa, 0xbb], 10);
    // JPEGTables (8) raw bytes.
    assert_exact(8, &[0xff, 0xd8, 0xff, 0xd9], 10);
    // SetTabIndex (66).
    assert_exact(66, &[3, 0, 7, 0], 10);
    // Metadata (77).
    assert_exact(77, b"<x/>\0", 10);
    // DebugID (63) 16 bytes.
    assert_exact(63, &[0x42; 16], 10);
    // DefineVideo (38).
    let mut payload = vec![7, 0];
    payload.extend_from_slice(b"movie.flv\0");
    assert_exact(38, &payload, 10);
    // FontRef (52).
    let mut payload = vec![9, 0];
    payload.extend_from_slice(b"font.swf\0");
    assert_exact(52, &payload, 10);
    // NameCharacter (40) with type.
    let mut payload = vec![5, 0];
    payload.extend_from_slice(b"hero\0");
    payload.extend_from_slice(&[3, 0]);
    assert_exact(40, &payload, 10);
    // Protect (24): empty and hashed forms.
    assert_exact(24, &[0, 0], 10);
    let mut payload = vec![0, 0];
    payload.extend_from_slice(b"abc123\0");
    assert_exact(24, &payload, 10);
    // CharacterSet (51).
    assert_exact(51, &[1, 0, 2, 0], 10);
    // ShowFrame / End empty payloads.
    assert_exact(1, &[], 10);
    assert_exact(0, &[], 10);
}

#[test]
fn simple_family_header_and_flags_round_trip() {
    // FileAttributes (69): useGPU + actionScript3.
    // bits: reservedA0 directBlit0 gpu1 metadata0 as3=1 ... reservedC 0.
    let tag = assert_exact(69, &[0x28, 0, 0, 0], 10);
    match tag {
        ResolvedTag::FileAttributes(t) => {
            assert!(t.use_gpu);
            assert!(t.action_script3);
        }
        other => panic!("expected FileAttributes, got {other:?}"),
    }
    // ProductInfo (41, v>=7).
    let mut payload = Vec::new();
    payload.extend_from_slice(&6u32.to_le_bytes()); // productID
    payload.extend_from_slice(&1u32.to_le_bytes()); // edition
    payload.push(11); // major
    payload.push(5); // minor
    payload.extend_from_slice(&100u32.to_le_bytes());
    payload.extend_from_slice(&200u32.to_le_bytes());
    payload.extend_from_slice(&0x1111_2222u32.to_le_bytes());
    payload.extend_from_slice(&0x3333_4444u32.to_le_bytes());
    let tag = assert_exact(41, &payload, 10);
    match tag {
        ResolvedTag::ProductInfo(t) => assert_eq!(t.major_version, 11),
        other => panic!("expected ProductInfo, got {other:?}"),
    }
    // SerialNumber (41, v<7): string payload.
    assert_exact(41, b"SN-123\0", 6);
    // EnableDebugger2 (64) with and without hash.
    let mut payload = vec![0x75, 0x19];
    payload.extend_from_slice(b"hash\0");
    assert_exact(64, &payload, 10);
    assert_exact(64, &[0x75, 0x19], 10);
    // EnableTelemetry (93): reserved UB16 then hash bytes.
    // reserved 0x1234 stored as UB16 big-endian bits -> bytes [0x12, 0x34].
    let mut payload = vec![0x12, 0x34];
    payload.extend_from_slice(&[0xab; 32]);
    assert_exact(93, &payload, 10);
    // GenCommand (49) movie type: type=1, depth=3, command+params.
    let mut payload = Vec::new();
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&3u16.to_le_bytes());
    payload.extend_from_slice(b"cmdName\x00p1\x00v1\x00\x00");
    assert_round_trip(49, &payload, 10);
}

#[test]
fn sound_family_round_trip() {
    // StartSound (15): id + SOUNDINFO (no envelope/loops).
    // flags byte: reserved(2)=0 stop0 nomulti0 env0 loops0 out0 in0 -> 0.
    assert_exact(15, &[5, 0, 0], 10);
    // StartSound2 (89): class name + SOUNDINFO.
    let mut payload = Vec::new();
    payload.extend_from_slice(b"MySound\0");
    payload.push(0b0010_0000); // syncNoMultiple bit (bit order MSB first)
    assert_round_trip(89, &payload, 10);
    // SoundStreamBlock (19): raw bytes.
    assert_exact(19, &[9, 8, 7, 6], 10);
    // DefineSound (14): id, format byte, sampleCount, data.
    // format UB4=3 (MP3), rate UB2=2, size1, type1 -> 0b0011_1011 = 0x3b? bits: 0011 10 1 1.
    let mut payload = vec![4, 0, 0x3b];
    payload.extend_from_slice(&1000u32.to_le_bytes());
    payload.extend_from_slice(&[0xaa, 0xbb]);
    let tag = assert_exact(14, &payload, 10);
    match tag {
        ResolvedTag::DefineSound(t) => {
            assert_eq!(t.sound_format, 3);
            assert_eq!(t.sound_sample_count, 1000);
        }
        other => panic!("expected DefineSound, got {other:?}"),
    }
    // SoundStreamHead2 (45) MP3 with latencySeek.
    // header byte: reserved4=0 rate2=2 size1 type0 compression4=2 rate2=1 size0 type1
    // bits: 0000 10 0 0 | 0010 01 0 1 = 0x22 0x29; sampleCount UI16; latency SI16.
    let mut payload = vec![0x22, 0x29];
    payload.extend_from_slice(&512u16.to_le_bytes());
    payload.extend_from_slice(&(-3i16).to_le_bytes());
    let tag = assert_round_trip(45, &payload, 10).0;
    match tag {
        ResolvedTag::SoundStreamHead2(t) => {
            assert_eq!(t.fields.stream_sound_compression, 2);
            assert_eq!(t.fields.latency_seek, -3);
        }
        other => panic!("expected SoundStreamHead2, got {other:?}"),
    }
}

#[test]
fn bits_family_round_trip_exact() {
    // DefineBits (6): id + jpeg bytes.
    assert_exact(6, &[1, 0, 0xff, 0xd8, 0x00], 10);
    // DefineBitsJPEG2 (21).
    assert_exact(21, &[2, 0, 0xff, 0xd8], 10);
    // DefineBitsJPEG3 (35): id, alphaOffset UI32, image, alpha.
    let mut payload = vec![3, 0];
    payload.extend_from_slice(&2u32.to_le_bytes());
    payload.extend_from_slice(&[0xaa, 0xbb, 0xcc]);
    assert_exact(35, &payload, 10);
    // DefineBitsJPEG4 (90): id, offset UI32 (=imageLen+2), deblock UI16, image, alpha.
    let mut payload = vec![4, 0];
    payload.extend_from_slice(&4u32.to_le_bytes());
    payload.extend_from_slice(&7u16.to_le_bytes());
    payload.extend_from_slice(&[0xaa, 0xbb, 0xcc]);
    assert_exact(90, &payload, 10);
    // DefineBitsLossless (20) 24-bit: format 5? use 4 (24BIT) — header only + zlib bytes.
    let mut payload = vec![5, 0, 4];
    payload.extend_from_slice(&2u16.to_le_bytes());
    payload.extend_from_slice(&3u16.to_le_bytes());
    payload.extend_from_slice(&[0x78, 0x9c, 0x00]);
    assert_exact(20, &payload, 10);
    // DefineBitsLossless2 (36) 8-bit colormapped (format 3): + colorTableSize.
    let mut payload = vec![6, 0, 3];
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.push(15);
    payload.extend_from_slice(&[0x78, 0x9c, 0x00]);
    assert_exact(36, &payload, 10);
}

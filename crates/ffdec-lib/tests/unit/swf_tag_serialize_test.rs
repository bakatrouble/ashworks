// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tag-serialization lane (FLEX-157, lane=tags):
//! per-family round trips — resolve a tag from
//! crafted payload bytes, serialize with
//! `get_data_bytes`, re-resolve, and require the
//! second serialization to be byte-identical
//! (parse -> serialize -> parse lossless). Fixed
//! layout families additionally require the first
//! serialization to equal the crafted payload.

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

#[test]
fn button_family_round_trip() {
    // DefineButton (7): record with blend+filter, end marker, action bytes.
    let mut payload: Vec<u8> = vec![0x0b, 0x00, 0x3b, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80];
    payload.push(0x01);
    payload.push(0x01);
    payload.extend_from_slice(&[0; 8]);
    payload.push(0x08);
    payload.push(0x09);
    payload.extend_from_slice(&[0x00, 0x96, 0x05]);
    let tag = assert_round_trip(7, &payload, 10).0;
    match tag {
        ResolvedTag::DefineButton(t) => assert_eq!(t.button_id, 11),
        other => panic!("expected DefineButton, got {other:?}"),
    }
    // DefineButton2 (34): record + cond actions.
    let payload2 = [
        0x0b, 0x00, 0x01, 0x09, 0x00, 0x01, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80, 0xcf, 0xa0,
        0x4e, 0x60, 0x00, 0x06, 0x00, 0x81, 0x83, 0x96, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let tag = assert_round_trip(34, &payload2, 10).0;
    match tag {
        ResolvedTag::DefineButton2(t) => {
            assert_eq!(t.characters.len(), 1);
            assert_eq!(t.actions.len(), 2);
        }
        other => panic!("expected DefineButton2, got {other:?}"),
    }
    // DefineButtonCxform (23): id + CXFORM tail bytes.
    let mut payload3 = vec![8, 0];
    payload3.extend_from_slice(&[0xcf, 0xa0, 0x73]);
    assert_round_trip(23, &payload3, 10);
    // DefineButtonSound (17): all-zero sound chars.
    assert_exact(17, &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0], 10);
    // No-script forms drop actions.
    let tag = resolve(34, &payload2, 10);
    let no_script = tag.get_data_no_script_bytes(10).expect("no-script bytes");
    let tag2 = resolve(34, &no_script, 10);
    match tag2 {
        ResolvedTag::DefineButton2(t) => assert!(t.actions.is_empty()),
        other => panic!("expected DefineButton2 no-script, got {other:?}"),
    }
}

#[test]
fn place_family_round_trip() {
    // PlaceObject (4) with CXFORM tail.
    let payload = [
        0x09, 0x00, 0x03, 0x00, 0x89, 0xa1, 0x87, 0x18, 0xcf, 0xa0, 0x73,
    ];
    assert_round_trip(4, &payload, 10);
    // PlaceObject (4) minimal: matrix-only bytes.
    let payload = [0x09, 0x00, 0x03, 0x00, 0x0a, 0xae, 0x80];
    assert_round_trip(4, &payload, 10);
    // PlaceObject2 (26) clip-actions raw records.
    let payload = [
        0x82, 0x02, 0x00, 0x09, 0x00, 0x00, 0x00, 0x80, 0x00, 0xaa, 0xbb,
    ];
    let tag = assert_round_trip(26, &payload, 10).0;
    match tag {
        ResolvedTag::PlaceObject2(t) => {
            let actions = t.clip_actions.clone().expect("clip actions");
            assert_eq!(actions.records_data.get_range_data(), vec![0xaa, 0xbb]);
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
    // PlaceObject3 (70) full layout (payload from the reader tests).
    let mut payload3: Vec<u8> = vec![0x66, 0x67, 0x07, 0x00, 0x09, 0x00, 0x0a, 0xae, 0x80];
    payload3.extend_from_slice(b"hero\0");
    payload3.extend_from_slice(&[0x04, 0x00]);
    payload3.push(0x01);
    payload3.push(0x01);
    payload3.extend_from_slice(&[0; 8]);
    payload3.push(0x08);
    payload3.extend_from_slice(&[0x05, 0x01, 0x00]);
    payload3.extend_from_slice(&[1, 2, 3, 4]);
    assert_round_trip(70, &payload3, 10);
    // PlaceObject4 (94): same layout + raw AMF tail.
    let mut payload4 = payload3.clone();
    payload4.extend_from_slice(&[0xaa, 0xbb]);
    let tag = assert_round_trip(94, &payload4, 10).0;
    match tag {
        ResolvedTag::PlaceObject4(t) => {
            let amf = t.amf_data.clone().expect("amf tail");
            assert_eq!(amf.get_range_data(), vec![0xaa, 0xbb]);
        }
        other => panic!("expected PlaceObject4, got {other:?}"),
    }
    // PlaceImagePrivate (85).
    let payload5 = [7, 0, 3, 0, 0x28, 0x45, 0xf1, 0x80];
    assert_round_trip(85, &payload5, 10);
}

#[test]
fn shape_family_round_trip() {
    // DefineShape (2) canonical payload from the reader tests.
    let payload = [
        0x0a, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x01, 0x14, 0x00, 0x00,
        0x00, 0xff, 0x11, 0x04, 0x9a, 0xb8, 0xd7, 0x83, 0x68, 0x00,
    ];
    let tag = assert_round_trip(2, &payload, 10).0;
    match tag {
        ResolvedTag::DefineShape(t) => assert_eq!(t.shape_id, 10),
        other => panic!("expected DefineShape, got {other:?}"),
    }
    // DefineShape4 (83): writer-built (shapeNum 4 needs
    // LINESTYLE2 bodies the shape-1 payload lacks).
    {
        use ffdec_lib::flash::tags::define_shape4_tag::DefineShape4Tag;
        use ffdec_lib::flash::types::fill_style::FillStyle;
        use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
        use ffdec_lib::flash::types::line_style_array::LineStyleArray;
        use ffdec_lib::flash::types::line_style2::LineStyle2;
        use ffdec_lib::flash::types::rect::Rect;
        use ffdec_lib::flash::types::rgba::Rgba;
        use ffdec_lib::flash::types::shape_with_style::ShapeWithStyle;
        use ffdec_lib::flash::types::shaperecords::end_shape_record::EndShapeRecord;
        use ffdec_lib::flash::types::shaperecords::shape_record::ShapeRecord;
        let mut shape4 = DefineShape4Tag::new();
        shape4.shape_id = 10;
        shape4.shape_bounds = Rect::new(0, 100, 0, 100);
        shape4.edge_bounds = Rect::new(0, 50, 0, 50);
        shape4.shapes = ShapeWithStyle {
            fill_styles: FillStyleArray {
                fill_styles: vec![FillStyle {
                    fill_style_type: FillStyle::SOLID,
                    color: Some(Rgba::new(255, 0, 0, 255)),
                    ..FillStyle::default()
                }],
            },
            line_styles: LineStyleArray::V2(vec![LineStyle2 {
                width: 20,
                color: Some(Rgba::new(0, 0, 255, 255)),
                ..LineStyle2::default()
            }]),
            num_fill_bits: 0,
            num_line_bits: 0,
            shape_records: vec![ShapeRecord::End(EndShapeRecord::default())],
        };
        let resolved = ResolvedTag::DefineShape4(shape4);
        let bytes = resolved.get_data_bytes(10).expect("shape4 bytes");
        let tag = assert_round_trip(83, &bytes, 10).0;
        match tag {
            ResolvedTag::DefineShape4(t) => {
                assert_eq!(t.shape_id, 10);
                assert_eq!(t.shapes.fill_styles.fill_styles.len(), 1);
            }
            other => panic!("expected DefineShape4, got {other:?}"),
        }
    }
    // DefineMorphShape (46).
    let mut morph: Vec<u8> = vec![0x0f, 0x00];
    morph.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    morph.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    morph.extend_from_slice(&25u32.to_le_bytes());
    morph.extend_from_slice(&[0x01, 0x00, 10, 20, 30, 40, 50, 60, 70, 80]);
    morph.extend_from_slice(&[0x01, 0x14, 0x00, 0x1e, 0x00, 1, 2, 3, 4, 5, 6, 7, 8]);
    morph.extend_from_slice(&[0x11, 0x00]);
    morph.extend_from_slice(&[0x11, 0x00]);
    let tag = assert_round_trip(46, &morph, 10).0;
    match tag {
        ResolvedTag::DefineMorphShape(t) => assert_eq!(t.character_id, 15),
        other => panic!("expected DefineMorphShape, got {other:?}"),
    }
}

#[test]
fn text_font_family_round_trip() {
    // DefineText (11) canonical payload.
    let payload = [
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x0a, 0xae, 0x80, 0x05, 0x08, 0x8d, 0x09, 0x00, 0xff,
        0x00, 0x00, 0xfb, 0xff, 0x64, 0x00, 0x02, 0x18, 0x51, 0x3f, 0x80, 0x00,
    ];
    let tag = assert_round_trip(11, &payload, 10).0;
    match tag {
        ResolvedTag::DefineText(t) => assert_eq!(t.character_id, 12),
        other => panic!("expected DefineText, got {other:?}"),
    }
    // DefineEditText (37) full layout.
    let mut edit: Vec<u8> = vec![0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0xc7, 0x6a, 0x09, 0x00];
    edit.extend_from_slice(&100u16.to_le_bytes());
    edit.extend_from_slice(&[255, 0, 0, 128]);
    edit.extend_from_slice(&42u16.to_le_bytes());
    edit.push(2);
    edit.extend_from_slice(&10u16.to_le_bytes());
    edit.extend_from_slice(&20u16.to_le_bytes());
    edit.extend_from_slice(&5u16.to_le_bytes());
    edit.extend_from_slice(&(-3i16).to_le_bytes());
    edit.extend_from_slice(b"myVar\0");
    edit.extend_from_slice(b"Hello\0");
    let tag = assert_round_trip(37, &edit, 10).0;
    match tag {
        ResolvedTag::DefineEditText(t) => {
            assert_eq!(t.variable_name, "myVar");
            assert_eq!(t.initial_text.as_deref(), Some("Hello"));
        }
        other => panic!("expected DefineEditText, got {other:?}"),
    }
    // DefineFont (10): id 5, offsets [4, 6], two end-record shapes.
    let payload = [0x05, 0x00, 0x04, 0x00, 0x06, 0x00, 0x11, 0x00, 0x11, 0x00];
    assert_round_trip(10, &payload, 10);
    // DefineFont4 (91).
    let mut font4: Vec<u8> = vec![0x06, 0x00, 0x05];
    font4.extend_from_slice(b"Embedded\0");
    font4.extend_from_slice(&[0xaa, 0xbb, 0xcc]);
    assert_exact(91, &font4, 10);
    // DefineFontName (88).
    let mut name: Vec<u8> = vec![6, 0];
    name.extend_from_slice(b"Name\0");
    name.extend_from_slice(b"(c) me\0");
    assert_exact(88, &name, 10);
    // DefineFontAlignZones (73): id, hint/reserved byte, one zone record (empty data + masks).
    // UB2 hint=1, UB6 reserved=0 -> 0b01000000 = 0x40; then zone: count0, UB6 0 + maskY0 maskX1 -> bits 000000 0 1 padded -> 0x01... reader aligns after record.
    let payload = [6, 0, 0x40, 0x00, 0x01];
    let tag = assert_round_trip(73, &payload, 10).0;
    match tag {
        ResolvedTag::DefineFontAlignZones(t) => assert_eq!(t.zone_table.len(), 1),
        other => panic!("expected DefineFontAlignZones, got {other:?}"),
    }
    // DefineFontInfo (13): narrow codes.
    let mut info: Vec<u8> = vec![6, 0, 1, b'F', 0x04];
    info.extend_from_slice(&[65, 66]);
    assert_round_trip(13, &info, 10);
}

#[test]
fn sprite_action_assets_round_trip() {
    // DefineSprite (39): spriteId 7, frameCount 1, ShowFrame, DoAction(raw), End.
    let mut sprite: Vec<u8> = vec![7, 0, 1, 0];
    // ShowFrame short header: (1 << 6) | 0 = 0x40,0x00
    sprite.extend_from_slice(&[0x40, 0x00]);
    // DoAction (12) payload [0x96, 0x05, 0x00]: header (12<<6)|3 = 0x0300|3 -> bytes 0x03,0x03
    sprite.extend_from_slice(&[0x03, 0x03, 0x96, 0x05, 0x00]);
    // End (0): 0x00,0x00
    sprite.extend_from_slice(&[0x00, 0x00]);
    let tag = assert_round_trip(39, &sprite, 10).0;
    match tag {
        ResolvedTag::DefineSprite(t) => {
            assert_eq!(t.sprite_id, 7);
            assert_eq!(t.sub_tags.len(), 2);
        }
        other => panic!("expected DefineSprite, got {other:?}"),
    }
    // No-script sprite drops the DoAction sub-tag.
    let tag = resolve(39, &sprite, 10);
    let no_script = tag
        .get_data_no_script_bytes(10)
        .expect("sprite no-script bytes");
    let tag2 = resolve(39, &no_script, 10);
    match tag2 {
        ResolvedTag::DefineSprite(t) => assert_eq!(t.sub_tags.len(), 1),
        other => panic!("expected DefineSprite no-script, got {other:?}"),
    }
    // DoABC (72) minimal valid ABC (minor 16/major 46, empty pools).
    let abc_bytes: Vec<u8> = vec![
        16, 0, 46, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0,
    ];
    assert_round_trip(72, &abc_bytes, 10); // model re-encode: stable, not byte-exact
    // DoABC2 (82): flags UI32 + name + abc bytes.
    let mut abc2: Vec<u8> = Vec::new();
    abc2.extend_from_slice(&1u32.to_le_bytes());
    abc2.extend_from_slice(b"pkg\0");
    abc2.extend_from_slice(&abc_bytes);
    assert_round_trip(82, &abc2, 10);
    // DoAction (12) raw.
    assert_exact(12, &[0x96, 0x05, 0x00], 10);
    // DoInitAction (59): spriteId + raw.
    assert_exact(59, &[9, 0, 0x00], 10);
    // DefineBinaryData (87): id + reserved UI32 + data.
    let mut bin: Vec<u8> = vec![3, 0];
    bin.extend_from_slice(&0u32.to_le_bytes());
    bin.extend_from_slice(b"DATA");
    assert_exact(87, &bin, 10);
    // DefineScalingGrid (78): id + RECT.
    let mut grid: Vec<u8> = vec![5, 0];
    grid.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    assert_round_trip(78, &grid, 10);
    // ExportAssets (56) / SymbolClass (76): count + (id, name) pairs.
    let mut assets: Vec<u8> = vec![2, 0];
    assets.extend_from_slice(&[10, 0]);
    assets.extend_from_slice(b"one\0");
    assets.extend_from_slice(&[11, 0]);
    assets.extend_from_slice(b"two\0");
    assert_exact(56, &assets, 10);
    assert_exact(76, &assets, 10);
    // ImportAssets (57): url + pairs.
    let mut import: Vec<u8> = Vec::new();
    import.extend_from_slice(b"lib.swf\0");
    import.extend_from_slice(&assets);
    assert_exact(57, &import, 10);
    // ImportAssets2 (71) without digest.
    let mut import2: Vec<u8> = Vec::new();
    import2.extend_from_slice(b"lib.swf\0");
    import2.push(1); // downloadNow
    import2.push(0); // no digest
    import2.extend_from_slice(&assets);
    assert_exact(71, &import2, 10);
    // DefineSceneAndFrameLabelData (86): encoded U32 counts.
    // scenes: count1 offset5 name "s1"; frames: count1 num2 name "f1".
    let payload = [1, 5, b's', b'1', 0, 1, 2, b'f', b'1', 0];
    let tag = assert_exact(86, &payload, 10);
    match tag {
        ResolvedTag::DefineSceneAndFrameLabelData(t) => {
            assert_eq!(t.scene_names, vec!["s1".to_string()]);
            assert_eq!(t.frame_names, vec!["f1".to_string()]);
        }
        other => panic!("expected SceneAndFrameLabelData, got {other:?}"),
    }
    // CSMSettings (74): textId, flags byte, two FLOATs, reserved2.
    // flags: useFlashType UB2=1, gridFit UB3=2, reserved UB3=0 -> 01 010 000 = 0x48.
    let mut csm: Vec<u8> = vec![9, 0, 0x48];
    csm.extend_from_slice(&1.5f32.to_le_bytes());
    csm.extend_from_slice(&2.5f32.to_le_bytes());
    csm.push(7);
    assert_exact(74, &csm, 10);
}

#[test]
fn gfx_simple_family_round_trip() {
    use ffdec_lib::flash::tags::gfx::resolve_gfx_tag::resolve_gfx_tag;
    fn resolve_gfx(id: i32, payload: &[u8]) -> ResolvedTag {
        let stub = stub_for(id, payload);
        let tag = resolve_gfx_tag(&stub, true);
        assert!(
            !matches!(tag, ResolvedTag::Error(_)),
            "gfx tag id {id} failed to resolve"
        );
        tag
    }
    fn assert_gfx_stable(id: i32, payload: &[u8]) -> Vec<u8> {
        let tag = resolve_gfx(id, payload);
        let bytes1 = tag.get_data_bytes(3).expect("gfx serialization");
        let tag2 = resolve_gfx(id, &bytes1);
        let bytes2 = tag2.get_data_bytes(3).expect("gfx reserialization");
        assert_eq!(bytes1, bytes2, "gfx tag id {id} not stable");
        bytes1
    }
    // DefineGradientMap (1004).
    let mut payload: Vec<u8> = vec![0x03, 0x00];
    payload.extend_from_slice(&[5, 0, 9, 0, 12, 0]);
    let bytes = assert_gfx_stable(1004, &payload);
    assert_eq!(bytes, payload);
    // DefineExternalGradient (1003).
    let mut grad: Vec<u8> = vec![4, 0, 1, 0, 0x20, 0x00];
    grad.push(3);
    grad.extend_from_slice(b"grad");
    let bytes = assert_gfx_stable(1003, &grad);
    assert_eq!(bytes, grad);
    // ExporterInfo (1000) version >= 0x10a with code offsets.
    let mut info: Vec<u8> = Vec::new();
    info.extend_from_slice(&0x10au16.to_le_bytes());
    info.extend_from_slice(&3u32.to_le_bytes()); // flags
    info.extend_from_slice(&5u16.to_le_bytes()); // bitmapFormat
    info.push(2);
    info.extend_from_slice(b"px"); // prefix netstring
    info.push(4);
    info.extend_from_slice(b"name"); // swfName
    info.extend_from_slice(&2u16.to_le_bytes());
    info.extend_from_slice(&100u32.to_le_bytes());
    info.extend_from_slice(&200u32.to_le_bytes());
    let bytes = assert_gfx_stable(1000, &info);
    assert_eq!(bytes, info);
    // DefineSubImage (1008).
    let payload = [1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0];
    let bytes = assert_gfx_stable(1008, &payload);
    assert_eq!(bytes, payload);
}

#[test]
fn write_tag_with_matrix_and_clone_undo() {
    use ffdec_lib::flash::swf_output_stream::SwfOutputStream;
    use ffdec_lib::flash::types::matrix::Matrix;
    // PlaceObject2 (26): character + matrix flags.
    // flags 0x06: matrix+character (MSB-first bit order)
    let payload = [0x06, 0x02, 0x00, 0x09, 0x00, 0x0a, 0xae, 0x80];
    let mut tag = resolve(26, &payload, 10);
    let replacement = Matrix {
        translate_x: 777,
        translate_y: -5,
        ..Matrix::default()
    };
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    tag.write_tag_with_matrix(&mut sos, &replacement)
        .expect("writeTagWithMatrix");
    let bytes = sos.finish();
    // Original tag state untouched by the substituted write.
    match &tag {
        ResolvedTag::PlaceObject2(t) => {
            assert_ne!(t.matrix.clone().unwrap_or_default().translate_x, 777);
            assert!(!t.tag.is_modified());
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
    let reparsed = resolve(26, &bytes[2..], 10);
    match reparsed {
        ResolvedTag::PlaceObject2(t) => {
            assert_eq!(t.matrix.expect("matrix").translate_x, 777);
        }
        other => panic!("expected PlaceObject2 reparsed, got {other:?}"),
    }
    // clone_tag round-trips through serialization.
    let cloned = tag.clone_tag(10).expect("clone");
    assert_eq!(
        cloned.get_data_bytes(10).expect("clone bytes"),
        tag.get_data_bytes(10).expect("orig bytes")
    );
    // undo restores the originally parsed fields.
    match &mut tag {
        ResolvedTag::PlaceObject2(t) => {
            t.depth = 42;
            t.tag.set_modified(true);
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
    assert!(tag.undo(10).expect("undo"));
    match tag {
        ResolvedTag::PlaceObject2(t) => {
            assert_eq!(t.depth, 2);
            assert!(!t.tag.is_modified());
        }
        other => panic!("expected PlaceObject2 after undo, got {other:?}"),
    }
    // Unsupported variant errors like the Java abstract method's absence.
    let mut other_tag = resolve(9, &[1, 2, 3], 10);
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    assert!(
        other_tag
            .write_tag_with_matrix(&mut sos, &replacement)
            .is_err()
    );
}

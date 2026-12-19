// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tag-serialization lane (FLEX-157, lane=tags):
//! SWF-level save path — `Swf::save_to` byte
//! round-trips (none/zlib/lzma/gfx),
//! `checkInvalidSprites`, and export/class
//! assignment.

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::swf_compression::SwfCompression;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[expect(clippy::unwrap_used, reason = "test helper sizes are tiny")]
fn tag_bytes(id: i32, payload: &[u8]) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::new();
    if payload.len() < 63 {
        bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    } else {
        bytes.extend_from_slice(&tag_header_word(id, 63));
        bytes.extend_from_slice(
            &u32::try_from(payload.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
    }
    bytes.extend_from_slice(payload);
    bytes
}

#[expect(clippy::unwrap_used, reason = "test helper builds a minimal SWF")]
fn swf_with_tags(tags: &[(i32, Vec<u8>)], version: u8) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(version);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    for (id, payload) in tags {
        data.extend_from_slice(&tag_bytes(*id, payload));
    }
    data.extend_from_slice(&tag_header_word(0, 0));
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    data
}

fn shape_payload() -> Vec<u8> {
    vec![
        0x0a, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x01, 0x00, 0xff, 0x00, 0x00, 0x01, 0x14, 0x00, 0x00,
        0x00, 0xff, 0x11, 0x04, 0x9a, 0xb8, 0xd7, 0x83, 0x68, 0x00,
    ]
}

#[test]
fn save_uncompressed_round_trip_stable() {
    let data = swf_with_tags(&[(9, vec![1, 2, 3]), (1, vec![])], 10);
    let mut swf = Swf::from_bytes(&data).expect("parse");
    let saved1 = swf.save_to().expect("save");
    assert_eq!(&saved1[..3], b"FWS");
    assert_eq!(saved1[3], 10);
    let mut swf2 = Swf::from_bytes(&saved1).expect("reparse");
    assert_eq!(swf2.tags.len(), 2);
    match &swf2.tags[0] {
        ResolvedTag::SetBackgroundColor(tag) => {
            assert_eq!(tag.background_color.red, 1);
            assert_eq!(tag.background_color.blue, 3);
        }
        other => panic!("expected SetBackgroundColor, got {other:?}"),
    }
    let saved2 = swf2.save_to().expect("second save");
    assert_eq!(saved1, saved2, "uncompressed save not stable");
    // SHA-256 bookkeeping tracks the saved image (SWF.java:1882).
    assert_eq!(swf2.get_hash_sha256().len(), 64);
    assert_ne!(
        swf2.get_hash_sha256(),
        "0000000000000000000000000000000000000000000000000000000000000000"
    );
}

#[test]
fn save_zlib_round_trip() {
    let data = swf_with_tags(&[(9, vec![9, 8, 7]), (1, vec![])], 10);
    let mut swf = Swf::from_bytes(&data).expect("parse");
    swf.compression = SwfCompression::Zlib;
    let saved = swf.save_to().expect("zlib save");
    assert_eq!(&saved[..3], b"CWS");
    let reparsed = Swf::from_bytes(&saved).expect("reparse zlib");
    assert_eq!(reparsed.compression, SwfCompression::Zlib);
    match &reparsed.tags[0] {
        ResolvedTag::SetBackgroundColor(tag) => assert_eq!(tag.background_color.green, 8),
        other => panic!("expected SetBackgroundColor, got {other:?}"),
    }
}

#[test]
fn save_lzma_round_trip() {
    let data = swf_with_tags(&[(9, vec![4, 5, 6]), (1, vec![])], 10);
    let mut swf = Swf::from_bytes(&data).expect("parse");
    swf.compression = SwfCompression::Lzma;
    let saved = swf.save_to().expect("lzma save");
    assert_eq!(&saved[..3], b"ZWS");
    let reparsed = Swf::from_bytes(&saved).expect("reparse lzma");
    assert_eq!(reparsed.compression, SwfCompression::Lzma);
    match &reparsed.tags[0] {
        ResolvedTag::SetBackgroundColor(tag) => assert_eq!(tag.background_color.blue, 6),
        other => panic!("expected SetBackgroundColor, got {other:?}"),
    }
    // Re-save of the LZMA-parsed movie stays parseable.
    let mut reparsed = reparsed;
    let saved2 = reparsed.save_to().expect("second lzma save");
    let reparsed2 = Swf::from_bytes(&saved2).expect("reparse second lzma");
    assert_eq!(reparsed2.tags.len(), 2);
}

#[test]
fn save_gfx_header() {
    let data = swf_with_tags(&[(9, vec![1, 1, 1])], 10);
    let mut swf = Swf::from_bytes(&data).expect("parse");
    let saved = swf.save_to_with(true, false).expect("gfx save");
    assert_eq!(&saved[..3], b"GFX");
}

#[test]
fn check_invalid_sprites_replaces_recursive() {
    // Outer sprite 7 contains sprite 7 (recursive) + End.
    let inner = tag_bytes(39, &[7, 0, 0, 0, 0, 0]);
    let mut outer_payload: Vec<u8> = vec![7, 0, 1, 0];
    outer_payload.extend_from_slice(&inner);
    outer_payload.extend_from_slice(&tag_header_word(0, 0));
    let data = swf_with_tags(&[(39, outer_payload)], 10);
    let swf = Swf::from_bytes(&data).expect("parse");
    assert_eq!(swf.tags.len(), 1);
    match &swf.tags[0] {
        ResolvedTag::Error(stub) => assert_eq!(stub.tag.tag_name, "InvalidSprite"),
        other => panic!("expected InvalidSprite stub, got {other:?}"),
    }
    // A non-recursive sprite survives.
    let inner = tag_bytes(39, &[8, 0, 0, 0, 0, 0]);
    let mut outer_payload: Vec<u8> = vec![7, 0, 1, 0];
    outer_payload.extend_from_slice(&inner);
    outer_payload.extend_from_slice(&tag_header_word(0, 0));
    let data = swf_with_tags(&[(39, outer_payload)], 10);
    let swf = Swf::from_bytes(&data).expect("parse valid sprite");
    assert!(matches!(swf.tags[0], ResolvedTag::DefineSprite(_)));
}

#[test]
fn assign_export_and_class_names() {
    // DefineShape (2) id 10, ExportAssets (56) 10->com.example.Foo,
    // SymbolClass (76) 10->com.example.Bar.
    let mut export_payload: Vec<u8> = vec![1, 0, 10, 0];
    export_payload.extend_from_slice(b"com.example.Foo\0");
    let mut symbol_payload: Vec<u8> = vec![1, 0, 10, 0];
    symbol_payload.extend_from_slice(b"com.example.Bar\0");
    let data = swf_with_tags(
        &[
            (2, shape_payload()),
            (56, export_payload.clone()),
            (76, symbol_payload),
            (1, vec![]),
        ],
        10,
    );
    let swf = Swf::from_bytes(&data).expect("parse");
    match &swf.tags[0] {
        ResolvedTag::DefineShape(tag) => {
            assert_eq!(
                tag.export_name.as_deref(),
                Some("com.example.Foo"),
                "export name assigned at parse (Java ctor)"
            );
            assert_eq!(tag.class_names, vec!["com.example.Bar".to_string()]);
        }
        other => panic!("expected DefineShape, got {other:?}"),
    }
    assert_eq!(swf.get_export_name(10).as_deref(), Some("com.example.Foo"));
    assert_eq!(swf.get_character_id_by_class("com.example.Bar"), Some(10));
    // Character without export assignment reads back empty, not missing.
    let data2 = swf_with_tags(&[(2, shape_payload())], 10);
    let swf2 = Swf::from_bytes(&data2).expect("parse plain");
    assert_eq!(swf2.get_export_name(10).as_deref(), Some(""));
    assert_eq!(swf2.get_export_name(999), None);
}

#[test]
fn modified_tag_reserializes_on_save() {
    let data = swf_with_tags(&[(9, vec![1, 2, 3])], 10);
    let mut swf = Swf::from_bytes(&data).expect("parse");
    match &mut swf.tags[0] {
        ResolvedTag::SetBackgroundColor(tag) => {
            tag.background_color.red = 99;
            tag.tag.set_modified(true);
        }
        other => panic!("expected SetBackgroundColor, got {other:?}"),
    }
    let saved = swf.save_to().expect("save");
    let reparsed = Swf::from_bytes(&saved).expect("reparse");
    match &reparsed.tags[0] {
        ResolvedTag::SetBackgroundColor(tag) => assert_eq!(tag.background_color.red, 99),
        other => panic!("expected SetBackgroundColor, got {other:?}"),
    }
}

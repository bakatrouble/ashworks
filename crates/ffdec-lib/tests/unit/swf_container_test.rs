// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-39 tests: SWF container model
//! (`Swf::from_bytes` / `from_uncompressed`,
//! character index, tag lookup).

use std::sync::Arc;

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;

#[allow(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[allow(clippy::unwrap_used, reason = "test helper sizes are tiny")]
fn tag_bytes(id: i32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = tag_header_word(id, i32::try_from(payload.len()).unwrap()).to_vec();
    bytes.extend_from_slice(payload);
    bytes
}

/// Minimal FWS: RECT(1,2,-1,3), 24.0 fps, 2 frames,
/// SetBackgroundColor(9) RGB(1,2,3), DefineBinaryData
/// (87) id 7 with data [9,8], a duplicate id-7
/// DefineBinaryData (data [5]), ShowFrame, End.
#[allow(clippy::unwrap_used, reason = "test helper sizes are tiny")]
fn minimal_swf() -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&tag_bytes(9, &[1, 2, 3]));
    // characterId 7, reserved UI32 0, data [9, 8]
    data.extend_from_slice(&tag_bytes(87, &[7, 0, 0, 0, 0, 0, 9, 8]));
    // duplicate character id 7, data [5]
    data.extend_from_slice(&tag_bytes(87, &[7, 0, 0, 0, 0, 0, 5]));
    data.extend_from_slice(&tag_bytes(1, &[]));
    data.extend_from_slice(&tag_header_word(0, 0));
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    data
}

#[test]
fn container_header_fields() {
    let data = minimal_swf();
    let swf = Swf::from_bytes(&data).unwrap();
    assert_eq!(swf.version, 10);
    assert_eq!(swf.file_size, i64::try_from(data.len()).unwrap());
    assert!(!swf.gfx);
    assert_eq!(swf.frame_rate, 24.0);
    assert_eq!(swf.frame_count, 2);
    assert_eq!(swf.display_rect.x_min, 1);
    assert_eq!(swf.display_rect.y_max, 3);
    assert!(swf.has_end_tag);
    assert_eq!(swf.uncompressed_data.len(), data.len());
}

#[test]
fn container_resolved_tags() {
    let swf = Swf::from_bytes(&minimal_swf()).unwrap();
    assert_eq!(swf.tags.len(), 4);
    assert!(matches!(swf.tags[0], ResolvedTag::SetBackgroundColor(_)));
    assert!(matches!(swf.tags[1], ResolvedTag::DefineBinaryData(_)));
    assert!(matches!(swf.tags[3], ResolvedTag::ShowFrame(_)));
}

#[test]
fn container_character_index_first_wins() {
    let swf = Swf::from_bytes(&minimal_swf()).unwrap();
    assert_eq!(swf.character_ids(), vec![7]);
    match swf.get_character(7) {
        Some(ResolvedTag::DefineBinaryData(tag)) => {
            assert_eq!(tag.character_id, 7);
            assert_eq!(tag.binary_data.get_range_data(), vec![9, 8]);
        }
        other => panic!("expected first DefineBinaryData id 7, got {other:?}"),
    }
    assert!(swf.get_character(99).is_none());
    assert_eq!(swf.tags_by_id(87).len(), 2);
    assert_eq!(swf.tags_by_id(9).len(), 1);
    assert!(swf.tags_by_id(82).is_empty());
}

#[test]
fn container_from_uncompressed_and_errors() {
    let data: Arc<[u8]> = Arc::from(minimal_swf());
    let swf = Swf::from_uncompressed(data).unwrap();
    assert_eq!(swf.version, 10);
    assert_eq!(swf.tags.len(), 4);

    // Truncated header and garbage signature error.
    assert!(Swf::from_bytes(b"FWS").is_err());
    assert!(Swf::from_bytes(b"XXX\x01\x08\x00\x00\x00").is_err());
}

/// FLEX-157 slice 0: DefineBitsLossless2 (tag id 36)
/// characters are collected by `character_tag_id`
/// (Java `CharacterTag` branch in `parseCharacters`).
#[test]
fn container_lossless2_character_collected() {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    // Tag 36, characterId 42, format 5 (32-bit ARGB),
    // width 1, height 1, zlib stub bytes [1, 2].
    data.extend_from_slice(&tag_bytes(36, &[42, 0, 5, 1, 0, 1, 0, 1, 2]));
    data.extend_from_slice(&tag_bytes(1, &[]));
    data.extend_from_slice(&tag_header_word(0, 0));
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    let swf = Swf::from_bytes(&data).unwrap();
    assert_eq!(swf.character_ids(), vec![42]);
    match swf.get_character(42) {
        Some(ResolvedTag::DefineBitsLossless2(tag)) => {
            assert_eq!(tag.character_id, 42);
            assert_eq!(tag.bitmap_format, 5);
        }
        other => panic!("expected DefineBitsLossless2 id 42, got {other:?}"),
    }
}

/// FLEX-233: parallel tag resolution must be
/// indistinguishable from sequential resolution.
/// The synthetic SWF carries 15 top-level tags
/// (above `MIN_PARALLEL_TAGS`) with per-index
/// distinct payloads, so any reordering or
/// payload mix-up changes the saved bytes.
#[allow(clippy::unwrap_used, reason = "test helper sizes are tiny")]
fn multi_tag_swf() -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    for i in 0..6_u8 {
        // SetBackgroundColor with a distinct RGB per index.
        data.extend_from_slice(&tag_bytes(9, &[i, i.wrapping_mul(2), 255 - i]));
        data.extend_from_slice(&tag_bytes(1, &[]));
    }
    // Distinct DefineBinaryData payloads; the id-7
    // duplicate must keep first-definition-wins.
    data.extend_from_slice(&tag_bytes(87, &[7, 0, 0, 0, 0, 0, 9, 8]));
    data.extend_from_slice(&tag_bytes(87, &[7, 0, 0, 0, 0, 0, 5]));
    data.extend_from_slice(&tag_bytes(87, &[8, 0, 0, 0, 0, 0, 1, 2, 3]));
    data.extend_from_slice(&tag_header_word(0, 0));
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    data
}

#[test]
fn container_parallel_resolve_matches_sequential() {
    let data = multi_tag_swf();
    let sequential = Swf::from_bytes_with_threads(&data, 1).unwrap();
    let parallel = Swf::from_bytes_with_threads(&data, 4).unwrap();
    assert!(
        sequential.tags.len() >= 8,
        "fixture must clear the parallel threshold"
    );
    let ids = |swf: &Swf| -> Vec<i32> { swf.tags.iter().map(|tag| tag.tag().id).collect() };
    assert_eq!(ids(&parallel), ids(&sequential));
    assert_eq!(parallel.character_ids(), sequential.character_ids());
    assert_eq!(parallel.character_ids(), vec![7, 8]);
    assert_eq!(parallel.get_hash_sha256(), sequential.get_hash_sha256());
    assert_eq!(
        parallel.save_to_byte_array(false).unwrap(),
        sequential.save_to_byte_array(false).unwrap()
    );
    // The uncompressed entry point agrees too.
    let backing: Arc<[u8]> = Arc::from(data.clone());
    let from_uncompressed = Swf::from_uncompressed_with_threads(backing, 4).unwrap();
    assert_eq!(ids(&from_uncompressed), ids(&sequential));
    assert_eq!(
        from_uncompressed.save_to_byte_array(false).unwrap(),
        sequential.save_to_byte_array(false).unwrap()
    );
}

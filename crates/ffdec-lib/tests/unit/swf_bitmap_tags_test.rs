// SPDX-License-Identifier: LGPL-3.0-or-later
//! DefineBits family, DefineSound,
//! PlaceImagePrivate.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::character_tag::CharacterTag;
use ffdec_lib::flash::tags::base::has_separate_alpha_channel::HasSeparateAlphaChannel;
use ffdec_lib::flash::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
use ffdec_lib::flash::tags::define_bits_tag::DefineBitsTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::TagStub;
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
fn stub_for(id: i32, payload: &[u8]) -> TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    if payload.len() < 63 {
        bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    } else {
        bytes.extend_from_slice(&tag_header_word(id, 0x3f));
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_bits_and_jpeg2_capture_payload() {
    match resolve_tag(&stub_for(6, &[0x07, 0x00, 0xff, 0xd8, 0xff])) {
        ResolvedTag::DefineBits(tag) => {
            assert_eq!(tag.character_id, 7);
            assert_eq!(tag.get_character_id(), 7);
            assert_eq!(tag.get_data(), vec![0xff, 0xd8, 0xff]);
            let fresh = DefineBitsTag::new();
            assert!(fresh.tag.force_write_as_long);
        }
        other => panic!("expected DefineBits, got {other:?}"),
    }

    match resolve_tag(&stub_for(21, &[0x08, 0x00, 1, 2, 3])) {
        ResolvedTag::DefineBitsJpeg2(tag) => {
            assert_eq!(tag.character_id, 8);
            assert_eq!(tag.get_data(), vec![1, 2, 3]);
        }
        other => panic!("expected DefineBitsJpeg2, got {other:?}"),
    }
}

#[test]
fn define_bits_lossless_formats() {
    // Colormapped: format 3 + table size byte.
    let payload = [0x09, 0x00, 3, 0x40, 0x00, 0x20, 0x00, 7, 1, 2, 3];
    match resolve_tag(&stub_for(20, &payload)) {
        ResolvedTag::DefineBitsLossless(tag) => {
            assert_eq!(
                tag.bitmap_format,
                DefineBitsLosslessTag::FORMAT_8BIT_COLORMAPPED
            );
            assert_eq!(tag.bitmap_width, 0x40);
            assert_eq!(tag.bitmap_height, 0x20);
            assert_eq!(tag.bitmap_color_table_size, 7);
            assert_eq!(tag.zlib_bitmap_data.get_range_data(), vec![1, 2, 3]);
        }
        other => panic!("expected DefineBitsLossless, got {other:?}"),
    }

    // 24-bit RGB: no table size byte.
    let payload = [0x09, 0x00, 5, 0x40, 0x00, 0x20, 0x00, 9, 9];
    match resolve_tag(&stub_for(20, &payload)) {
        ResolvedTag::DefineBitsLossless(tag) => {
            assert_eq!(tag.bitmap_color_table_size, 0);
            assert_eq!(tag.zlib_bitmap_data.get_range_data(), vec![9, 9]);
        }
        other => panic!("expected DefineBitsLossless, got {other:?}"),
    }

    let payload = [0x09, 0x00, 5, 0x40, 0x00, 0x20, 0x00, 9];
    match resolve_tag(&stub_for(36, &payload)) {
        ResolvedTag::DefineBitsLossless2(tag) => {
            assert_eq!(tag.bitmap_format, 5);
            assert_eq!(tag.get_character_id(), 9);
        }
        other => panic!("expected DefineBitsLossless2, got {other:?}"),
    }
}

#[test]
fn define_bits_jpeg3_splits_alpha_at_offset() {
    let mut payload: Vec<u8> = vec![0x0a, 0x00];
    payload.extend_from_slice(&3u32.to_le_bytes()); // alphaDataOffset
    payload.extend_from_slice(&[0xff, 0xd8, 0xff]); // image (3 bytes)
    payload.extend_from_slice(&[0x78, 0x9c]); // alpha bytes (opaque here)
    match resolve_tag(&stub_for(35, &payload)) {
        ResolvedTag::DefineBitsJpeg3(mut tag) => {
            assert_eq!(tag.character_id, 10);
            assert_eq!(tag.alpha_data_offset, 3);
            assert_eq!(tag.image_data.get_range_data(), vec![0xff, 0xd8, 0xff]);
            assert_eq!(tag.bitmap_alpha_data.get_range_data(), vec![0x78, 0x9c]);
            assert!(tag.has_alpha_channel());
            tag.set_image_alpha(vec![9, 9, 9]);
            assert_eq!(tag.get_image_alpha(), vec![9, 9, 9]);
        }
        other => panic!("expected DefineBitsJpeg3, got {other:?}"),
    }
}

#[test]
fn define_bits_jpeg4_deblock_param() {
    let mut payload: Vec<u8> = vec![0x0b, 0x00];
    payload.extend_from_slice(&5u32.to_le_bytes()); // offset incl. 2-byte deblock
    payload.extend_from_slice(&0x1234u16.to_le_bytes()); // deblockParam
    payload.extend_from_slice(&[1, 2, 3]);
    payload.extend_from_slice(&[0x78, 0x9c]);
    match resolve_tag(&stub_for(90, &payload)) {
        ResolvedTag::DefineBitsJpeg4(tag) => {
            assert_eq!(tag.character_id, 11);
            assert_eq!(tag.deblock_param, 0x1234);
            assert_eq!(tag.image_data.get_range_data(), vec![1, 2, 3]);
            assert!(tag.has_alpha_channel());
        }
        other => panic!("expected DefineBitsJpeg4, got {other:?}"),
    }
}

#[test]
fn define_sound_fields_and_character_tag_state() {
    // id 12, format byte: format2 rate1 size1 type0 -> 0010_01_1_0 = 0x26.
    let mut payload: Vec<u8> = vec![0x0c, 0x00, 0x26];
    payload.extend_from_slice(&44100u32.to_le_bytes());
    payload.extend_from_slice(&[0xaa, 0xbb]);
    match resolve_tag(&stub_for(14, &payload)) {
        ResolvedTag::DefineSound(mut tag) => {
            assert_eq!(tag.sound_id, 12);
            assert_eq!(tag.sound_format, 2);
            assert_eq!(tag.sound_rate, 1);
            assert!(tag.sound_size);
            assert!(!tag.sound_type);
            assert_eq!(tag.sound_sample_count, 44100);
            assert_eq!(tag.sound_data.get_range_data(), vec![0xaa, 0xbb]);
            let mut needed: HashSet<i32> = HashSet::new();
            tag.get_needed_characters(&mut needed);
            assert_eq!(needed, HashSet::from([12]));
            tag.set_class_names(vec!["a".to_string(), "b".to_string(), "a".to_string()]);
            assert_eq!(tag.get_class_names(), vec!["a", "b"]);
        }
        other => panic!("expected DefineSound, got {other:?}"),
    }
}

#[test]
fn place_image_private_guarded_reads() {
    let mut payload: Vec<u8> = vec![0x09, 0x00, 0x03, 0x00];
    payload.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    match resolve_tag(&stub_for(85, &payload)) {
        ResolvedTag::PlaceImagePrivate(tag) => {
            assert_eq!(tag.image_id, 9);
            assert_eq!(tag.depth, 3);
            assert_eq!(tag.bounds.x_min, 1);
            assert_eq!(tag.bounds.nbits, 5);
        }
        other => panic!("expected PlaceImagePrivate, got {other:?}"),
    }

    match resolve_tag(&stub_for(85, &[0x09, 0x00])) {
        ResolvedTag::PlaceImagePrivate(tag) => {
            assert_eq!(tag.depth, 0);
            assert_eq!(tag.bounds.nbits, 0);
        }
        other => panic!("expected PlaceImagePrivate, got {other:?}"),
    }
}

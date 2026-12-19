// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-16 tests: DefineVideo, ExportAssets,
//! ImportAssets(2), VideoFrame, DebugID, SetTabIndex,
//! SymbolClass, Metadata, SceneAndFrameLabelData,
//! DefineFontName, EnableTelemetry.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::import_tag::ImportTag;
use ffdec_lib::flash::tags::base::symbol_class_type_tag::SymbolClassTypeTag;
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
    let mut bytes: Vec<u8> = tag_header_word(id, i32::try_from(payload.len()).unwrap()).to_vec();
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[expect(clippy::unwrap_used, reason = "test helper pair counts are tiny")]
fn pairs_payload(pairs: &[(u16, &str)]) -> Vec<u8> {
    let mut payload: Vec<u8> = Vec::new();
    payload.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (id, name) in pairs {
        payload.extend_from_slice(&id.to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }
    payload
}

#[test]
fn define_video_and_video_frame() {
    let mut payload: Vec<u8> = vec![0x0b, 0x00];
    payload.extend_from_slice(b"clip.flv\0");
    match resolve_tag(&stub_for(38, &payload)) {
        ResolvedTag::DefineVideo(tag) => {
            assert_eq!(tag.video_id, 11);
            assert_eq!(tag.video_file_name, "clip.flv");
        }
        other => panic!("expected DefineVideo, got {other:?}"),
    }

    let mut payload: Vec<u8> = vec![0x05, 0x00, 0x07, 0x00];
    payload.extend_from_slice(&[0xaa, 0xbb]);
    match resolve_tag(&stub_for(61, &payload)) {
        ResolvedTag::VideoFrame(mut tag) => {
            assert_eq!(tag.stream_id, 5);
            assert_eq!(tag.frame_num, 7);
            assert_eq!(tag.video_data.get_range_data(), vec![0xaa, 0xbb]);
            assert_eq!(tag.get_character_id(), 5);
            tag.set_character_id(6);
            assert_eq!(tag.stream_id, 6);
        }
        other => panic!("expected VideoFrame, got {other:?}"),
    }
}

#[test]
fn export_and_symbol_class_maps() {
    let payload = pairs_payload(&[(1, "One"), (1, "Uno"), (2, "One")]);
    match resolve_tag(&stub_for(56, &payload)) {
        ResolvedTag::ExportAssets(tag) => {
            assert_eq!(tag.tags, vec![1, 1, 2]);
            let map = tag.get_tag_to_name_map();
            // First id wins; later duplicate name dropped too.
            assert_eq!(map.len(), 1);
            assert_eq!(map[&1], "One");
        }
        other => panic!("expected ExportAssets, got {other:?}"),
    }

    match resolve_tag(&stub_for(76, &pairs_payload(&[(3, "Cls"), (4, "Other")]))) {
        ResolvedTag::SymbolClass(tag) => {
            let map = tag.get_tag_to_name_map();
            assert_eq!(map.len(), 2);
            assert_eq!(map[&3], "Cls");
            assert_eq!(map[&4], "Other");
        }
        other => panic!("expected SymbolClass, got {other:?}"),
    }
}

#[test]
fn import_assets_and_import_assets2() {
    let mut payload: Vec<u8> = b"lib.swf\0".to_vec();
    payload.extend_from_slice(&pairs_payload(&[(9, "Nine")]));
    match resolve_tag(&stub_for(57, &payload)) {
        ResolvedTag::ImportAssets(mut tag) => {
            assert_eq!(tag.get_url(), "lib.swf");
            assert_eq!(tag.get_assets()[&9], "Nine");
            tag.set_url("other.swf");
            assert_eq!(tag.url, "other.swf");
            assert!(tag.tag.is_modified());
        }
        other => panic!("expected ImportAssets, got {other:?}"),
    }

    let mut payload: Vec<u8> = b"lib2.swf\0".to_vec();
    payload.push(1); // downloadNow
    payload.push(1); // hasDigest
    payload.extend_from_slice(&[0xabu8; 20]);
    payload.extend_from_slice(&pairs_payload(&[(4, "Four")]));
    match resolve_tag(&stub_for(71, &payload)) {
        ResolvedTag::ImportAssets2(tag) => {
            assert_eq!(tag.url, "lib2.swf");
            assert_eq!(tag.download_now, 1);
            assert_eq!(tag.has_digest, 1);
            assert_eq!(tag.sha1, "ab".repeat(20));
            assert_eq!(tag.get_assets()[&4], "Four");
        }
        other => panic!("expected ImportAssets2, got {other:?}"),
    }
}

#[test]
fn debug_id_tab_index_metadata() {
    let payload: Vec<u8> = (0u8..16).collect();
    match resolve_tag(&stub_for(63, &payload)) {
        ResolvedTag::DebugId(tag) => {
            assert_eq!(tag.debug_id, payload);
        }
        other => panic!("expected DebugId, got {other:?}"),
    }

    match resolve_tag(&stub_for(66, &[0x03, 0x00, 0x09, 0x00])) {
        ResolvedTag::SetTabIndex(tag) => {
            assert_eq!(tag.depth, 3);
            assert_eq!(tag.tab_index, 9);
        }
        other => panic!("expected SetTabIndex, got {other:?}"),
    }

    match resolve_tag(&stub_for(77, b"<x/>\0")) {
        ResolvedTag::Metadata(tag) => {
            assert_eq!(tag.xml_metadata, "<x/>");
        }
        other => panic!("expected Metadata, got {other:?}"),
    }

    // Unterminated string: Java swallows the error, field stays "".
    match resolve_tag(&stub_for(77, b"unterminated")) {
        ResolvedTag::Metadata(tag) => {
            assert_eq!(tag.xml_metadata, "");
        }
        other => panic!("expected Metadata, got {other:?}"),
    }
}

#[test]
fn scene_and_frame_label_data_encoded_u32() {
    // EncodedU32 single-byte counts/offsets (< 128 values).
    let mut payload: Vec<u8> = vec![2, 0, b'A', 0, 5, b'B', 0, 1, 7, b'f', 0];
    match resolve_tag(&stub_for(86, &payload)) {
        ResolvedTag::DefineSceneAndFrameLabelData(tag) => {
            assert_eq!(tag.scene_offsets, vec![0, 5]);
            assert_eq!(tag.scene_names, vec!["A", "B"]);
            assert_eq!(tag.frame_nums, vec![7]);
            assert_eq!(tag.frame_names, vec!["f"]);
        }
        other => panic!("expected DefineSceneAndFrameLabelData, got {other:?}"),
    }
    payload.clear();
}

#[test]
fn define_font_name_and_enable_telemetry() {
    let mut payload: Vec<u8> = vec![0x04, 0x00];
    payload.extend_from_slice(b"Arial\0");
    payload.extend_from_slice(b"copy\0");
    match resolve_tag(&stub_for(88, &payload)) {
        ResolvedTag::DefineFontName(mut tag) => {
            assert_eq!(tag.font_id, 4);
            assert_eq!(tag.font_name, "Arial");
            assert_eq!(tag.font_copyright, "copy");
            assert_eq!(tag.get_character_id(), 4);
            tag.set_character_id(8);
            assert_eq!(tag.font_id, 8);
            assert_eq!(tag.get_name_properties()["fid"], "8");
        }
        other => panic!("expected DefineFontName, got {other:?}"),
    }

    // UB16 reserved = 0x1234 -> bits 0001001000110100, then 32 hash bytes.
    let mut payload: Vec<u8> = vec![0x12, 0x34];
    payload.extend_from_slice(&[0xcd_u8; 32]);
    match resolve_tag(&stub_for(93, &payload)) {
        ResolvedTag::EnableTelemetry(tag) => {
            assert_eq!(tag.reserved, 0x1234);
            assert_eq!(tag.password_hash.as_deref(), Some("cd".repeat(32).as_str()));
        }
        other => panic!("expected EnableTelemetry, got {other:?}"),
    }

    match resolve_tag(&stub_for(93, &[0x00, 0x2a])) {
        ResolvedTag::EnableTelemetry(tag) => {
            assert_eq!(tag.reserved, 0x2a);
            assert!(tag.password_hash.is_none());
        }
        other => panic!("expected EnableTelemetry, got {other:?}"),
    }
}

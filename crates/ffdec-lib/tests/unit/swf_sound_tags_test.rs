// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-17 tests: StartSound(2), SoundStreamHead(2),
//! SoundStreamBlock, DefineVideoStream, DefineFontInfo2,
//! CSMSettings, DefineFontAlignZones, DoInitAction.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::font_info_tag::FontInfoTag;
use ffdec_lib::flash::tags::base::start_sound_base::StartSoundBase;
use ffdec_lib::flash::tags::define_video_stream_tag::DefineVideoStreamTag;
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

fn sound_info_bytes() -> Vec<u8> {
    // reserved=0 syncStop=1 syncNoMultiple=0 hasEnvelope=1
    // hasLoops=0 hasOutPoint=0 hasInPoint=1 -> 0b00101001.
    let mut bytes: Vec<u8> = vec![0x29];
    bytes.extend_from_slice(&1000u32.to_le_bytes()); // inPoint
    bytes.push(1); // envPoints
    bytes.extend_from_slice(&500u32.to_le_bytes()); // pos44
    bytes.extend_from_slice(&100u16.to_le_bytes()); // left
    bytes.extend_from_slice(&200u16.to_le_bytes()); // right
    bytes
}

#[test]
fn start_sound_reads_sound_info_envelope() {
    let mut payload: Vec<u8> = vec![0x07, 0x00];
    payload.extend_from_slice(&sound_info_bytes());
    match resolve_tag(&stub_for(15, &payload)) {
        ResolvedTag::StartSound(tag) => {
            assert_eq!(tag.sound_id, 7);
            assert_eq!(tag.get_character_id(), 7);
            assert_eq!(tag.get_sound_id(), 7);
            assert!(tag.get_sound_class_name().is_none());
            let info = tag.get_sound_info();
            assert!(info.sync_stop);
            assert!(!info.sync_no_multiple);
            assert!(info.has_envelope);
            assert!(!info.has_loops);
            assert!(!info.has_out_point);
            assert!(info.has_in_point);
            assert_eq!(info.in_point, 1000);
        }
        other => panic!("expected StartSound, got {other:?}"),
    }
}

#[test]
fn start_sound_traits_round_trip() {
    let mut payload: Vec<u8> = vec![0x07, 0x00];
    payload.extend_from_slice(&sound_info_bytes());
    match resolve_tag(&stub_for(15, &payload)) {
        ResolvedTag::StartSound(mut tag) => {
            let snapshot = tag.get_sound_info().clone();
            tag.set_sound_info(snapshot.clone());
            assert_eq!(tag.sound_info, snapshot);
            let info = tag.get_sound_info();
            assert_eq!(info.envelope_records.len(), 1);
            assert_eq!(info.envelope_records[0].pos44, 500);
            assert_eq!(info.envelope_records[0].left_level, 100);
            assert_eq!(info.envelope_records[0].right_level, 200);
        }
        other => panic!("expected StartSound, got {other:?}"),
    }
}

#[test]
fn start_sound2_reads_class_name() {
    let mut payload: Vec<u8> = b"cls\0".to_vec();
    payload.push(0x00); // all SOUNDINFO flags clear
    match resolve_tag(&stub_for(89, &payload)) {
        ResolvedTag::StartSound2(tag) => {
            assert_eq!(tag.sound_class_name, "cls");
            assert_eq!(tag.get_sound_id(), -1);
            assert_eq!(tag.get_sound_class_name(), Some("cls"));
            assert_eq!(tag.get_name_properties()["cls"], "cls");
        }
        other => panic!("expected StartSound2, got {other:?}"),
    }
}

#[test]
fn sound_stream_head_reads_fields() {
    // byte1: reserved0 rate1 size1 type0; byte2: mp3 rate3 size1 type0.
    let mut payload: Vec<u8> = vec![0x06, 0x2e];
    payload.extend_from_slice(&44100u16.to_le_bytes());
    payload.extend_from_slice(&(-5i16).to_le_bytes());
    match resolve_tag(&stub_for(18, &payload)) {
        ResolvedTag::SoundStreamHead(mut tag) => {
            assert_eq!(tag.fields.play_back_sound_rate, 1);
            assert!(tag.fields.play_back_sound_size);
            assert!(!tag.fields.play_back_sound_type);
            assert_eq!(tag.fields.stream_sound_compression, 2);
            assert_eq!(tag.fields.stream_sound_rate, 3);
            assert!(tag.fields.stream_sound_size);
            assert_eq!(tag.fields.stream_sound_sample_count, 44100);
            assert_eq!(tag.fields.latency_seek, -5);
            assert_eq!(tag.get_character_id(), -1);
            tag.set_character_id(42);
            assert_eq!(tag.get_name_properties()["cid"], "42");
            assert_eq!(tag.get_unique_id(), "42");
        }
        other => panic!("expected SoundStreamHead, got {other:?}"),
    }
}

#[test]
fn sound_stream_head2_and_block() {
    let mut payload: Vec<u8> = vec![0x06, 0x2e];
    payload.extend_from_slice(&44100u16.to_le_bytes());
    payload.extend_from_slice(&(-5i16).to_le_bytes());
    match resolve_tag(&stub_for(45, &payload)) {
        ResolvedTag::SoundStreamHead2(tag) => {
            assert_eq!(tag.fields.stream_sound_sample_count, 44100);
            assert_eq!(tag.fields.latency_seek, -5);
        }
        other => panic!("expected SoundStreamHead2, got {other:?}"),
    }

    match resolve_tag(&stub_for(19, &[1, 2, 3])) {
        ResolvedTag::SoundStreamBlock(tag) => {
            assert_eq!(tag.get_data(), vec![1, 2, 3]);
            assert!(tag.tag.remaining_data.is_none());
        }
        other => panic!("expected SoundStreamBlock, got {other:?}"),
    }
}

#[test]
fn define_video_stream_fields() {
    let mut payload: Vec<u8> = Vec::new();
    for value in [3u16, 10, 320, 240] {
        payload.extend_from_slice(&value.to_le_bytes());
    }
    payload.push(0x09); // reserved0 deblocking4 smoothing1
    payload.push(4); // codec VP6
    match resolve_tag(&stub_for(60, &payload)) {
        ResolvedTag::DefineVideoStream(tag) => {
            assert_eq!(tag.character_id, 3);
            assert_eq!(tag.num_frames, 10);
            assert_eq!(tag.width, 320);
            assert_eq!(tag.height, 240);
            assert_eq!(
                tag.video_flags_deblocking,
                DefineVideoStreamTag::DEBLOCKING_LEVEL3
            );
            assert!(tag.video_flags_smoothing);
            assert_eq!(tag.codec_id, DefineVideoStreamTag::CODEC_VP6);
        }
        other => panic!("expected DefineVideoStream, got {other:?}"),
    }
}

#[test]
fn define_font_info2_code_table_and_traits() {
    let mut payload: Vec<u8> = vec![0x05, 0x00];
    payload.push(1);
    payload.push(b'F'); // netstring name
    payload.push(0x2b); // reserved0 small ansi bold wide (+shift0 italic0)
    payload.push(7); // languageCode
    payload.extend_from_slice(&65u16.to_le_bytes());
    payload.extend_from_slice(&66u16.to_le_bytes());
    match resolve_tag(&stub_for(62, &payload)) {
        ResolvedTag::DefineFontInfo2(tag) => {
            assert_eq!(tag.font_id, 5);
            assert_eq!(tag.font_name, "F");
            assert!(tag.font_flags_small_text);
            assert!(tag.font_flags_ansi);
            assert!(tag.font_flags_bold);
            assert!(tag.font_flags_wide_codes);
            assert!(!tag.font_flags_italic);
            assert_eq!(tag.language_code.language_code, 7);
            assert_eq!(tag.code_table, vec![65, 66]);
            assert_eq!(tag.get_name_properties()["fid"], "5");
            assert!(tag.is_ansi());
            assert!(!tag.is_shift_jis());
        }
        other => panic!("expected DefineFontInfo2, got {other:?}"),
    }
}

#[test]
fn define_font_info2_code_table_mutations() {
    let mut payload: Vec<u8> = vec![0x05, 0x00];
    payload.push(1);
    payload.push(b'F');
    payload.push(0x2b);
    payload.push(7);
    payload.extend_from_slice(&65u16.to_le_bytes());
    payload.extend_from_slice(&66u16.to_le_bytes());
    match resolve_tag(&stub_for(62, &payload)) {
        ResolvedTag::DefineFontInfo2(mut tag) => {
            tag.add_font_character(1, 300);
            assert_eq!(tag.code_table, vec![65, 300, 66]);
            assert!(tag.tag.is_modified());
            tag.remove_font_character(1);
            assert_eq!(tag.code_table, vec![65, 66]);
            tag.set_font_flags_italic(true);
            assert!(tag.get_font_flags_italic());
        }
        other => panic!("expected DefineFontInfo2, got {other:?}"),
    }
}

#[test]
fn csm_settings_reads_fields() {
    let mut payload: Vec<u8> = vec![0x02, 0x00, 0x50];
    payload.extend_from_slice(&1.5f32.to_le_bytes());
    payload.extend_from_slice(&2.5f32.to_le_bytes());
    payload.push(9);
    match resolve_tag(&stub_for(74, &payload)) {
        ResolvedTag::CsmSettings(tag) => {
            assert_eq!(tag.text_id, 2);
            assert_eq!(tag.use_flash_type, 1);
            assert_eq!(tag.grid_fit, 2);
            assert_eq!(tag.reserved, 0);
            assert_eq!(tag.thickness, 1.5);
            assert_eq!(tag.sharpness, 2.5);
            assert_eq!(tag.reserved2, 9);
            assert_eq!(tag.get_character_id(), 2);
        }
        other => panic!("expected CsmSettings, got {other:?}"),
    }
}

#[test]
fn define_font_align_zones_reads_records() {
    let mut payload: Vec<u8> = vec![0x04, 0x00, 0x80];
    payload.push(1); // numZoneData
    payload.extend_from_slice(&0x3c00u16.to_le_bytes()); // alignment 1.0
    payload.extend_from_slice(&0x3800u16.to_le_bytes()); // range 0.5
    payload.push(0x02); // reserved6=0 maskY=1 maskX=0
    match resolve_tag(&stub_for(73, &payload)) {
        ResolvedTag::DefineFontAlignZones(tag) => {
            assert_eq!(tag.font_id, 4);
            assert_eq!(tag.csm_table_hint, 2);
            assert_eq!(tag.zone_table.len(), 1);
            assert_eq!(tag.zone_table[0].zonedata[0].alignment_coordinate, 1.0);
            assert_eq!(tag.zone_table[0].zonedata[0].range, 0.5);
            assert!(tag.zone_table[0].zone_mask_y);
            assert!(!tag.zone_table[0].zone_mask_x);
            assert_eq!(tag.get_name_properties()["fid"], "4");
        }
        other => panic!("expected DefineFontAlignZones, got {other:?}"),
    }
}

#[test]
fn do_init_action_captures_action_bytes() {
    match resolve_tag(&stub_for(59, &[12, 0, 1, 2, 3])) {
        ResolvedTag::DoInitAction(tag) => {
            assert_eq!(tag.sprite_id, 12);
            assert_eq!(tag.get_character_id(), 12);
            assert_eq!(tag.action_bytes.get_range_data(), vec![1, 2, 3]);
            assert_eq!(tag.script_name, "-");
        }
        other => panic!("expected DoInitAction, got {other:?}"),
    }
}

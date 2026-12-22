// SPDX-License-Identifier: LGPL-3.0-or-later
//! RemoveObject2, NameCharacter,
//! FrameLabel, GenCommand, FontRef, EnableDebugger,
//! ScriptLimits, FileAttributes, DoABC/DoABC2,
//! DefineScalingGrid, DefineBinaryData.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::character_tag::CharacterTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::TagStub;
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
fn stub_for(id: i32, payload: &[u8]) -> TagStub {
    let mut bytes: Vec<u8> = tag_header_word(id, i32::try_from(payload.len()).unwrap()).to_vec();
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

fn minimal_abc_bytes() -> Vec<u8> {
    // minor 16, major 46; every pool/method/instance/class/script
    // count is 1 with zeroed fields; no bodies.
    vec![
        16, 0, 46, 0, // minor, major
        1, 1, 1, 1, 1, 1, 1, // int/uint/double/string/ns/ns_set/multiname counts
        1, 0, 0, 0, 0, // method count + method (0 params/ret/name, flags 0)
        0, // metadata count
        1, 0, 0, 0, 0, 0, 0, // instance count + instance fields
        0, 0, // class fields (count shared with instances)
        1, 0, 0, // script count + script fields
        0, // body count
    ]
}

#[test]
fn remove_object2_depth_only() {
    let stub = stub_for(28, &[0x2a, 0x00]);
    match resolve_tag(&stub) {
        ResolvedTag::RemoveObject2(tag) => {
            assert_eq!(tag.depth, 42);
            let props = tag.get_name_properties();
            assert_eq!(props["dpt"], "42");
            assert!(!props.contains_key("chid"));
            assert_eq!(tag.get_export_file_name(), "RemoveObject2_42");
        }
        other => panic!("expected RemoveObject2, got {other:?}"),
    }
}

#[test]
fn name_character_with_and_without_type() {
    let mut payload: Vec<u8> = vec![0x07, 0x00];
    payload.extend_from_slice(b"hero\0");
    match resolve_tag(&stub_for(40, &payload)) {
        ResolvedTag::NameCharacter(tag) => {
            assert_eq!(tag.character_id, 7);
            assert_eq!(tag.name, "hero");
            assert_eq!(tag.character_type, -1);
            let props = tag.get_name_properties();
            assert_eq!(props["chid"], "7");
            assert_eq!(props["nm"], "\"hero\"");
        }
        other => panic!("expected NameCharacter, got {other:?}"),
    }

    let mut payload: Vec<u8> = vec![0x07, 0x00];
    payload.extend_from_slice(b"hero\0");
    payload.extend_from_slice(&6u16.to_le_bytes());
    match resolve_tag(&stub_for(40, &payload)) {
        ResolvedTag::NameCharacter(tag) => {
            assert_eq!(tag.character_type, 6);
        }
        other => panic!("expected NameCharacter, got {other:?}"),
    }
}

#[test]
fn frame_label_anchor_and_properties() {
    let mut payload: Vec<u8> = b"intro\0".to_vec();
    payload.push(1);
    match resolve_tag(&stub_for(43, &payload)) {
        ResolvedTag::FrameLabel(tag) => {
            assert_eq!(tag.get_label_name(), "intro");
            assert!(tag.is_named_anchor());
            assert_eq!(tag.get_name_properties()["name"], "\"intro\"");
        }
        other => panic!("expected FrameLabel, got {other:?}"),
    }
}

#[test]
fn gen_command_graphics_params_parse() {
    let mut payload: Vec<u8> = Vec::new();
    payload.extend_from_slice(&5u16.to_le_bytes()); // movie|graphics
    payload.extend_from_slice(&3u16.to_le_bytes()); // depth
    payload.extend_from_slice(&0x10u16.to_le_bytes()); // LOOP flag
    payload.extend_from_slice(&9u16.to_le_bytes()); // frameNum
    payload.extend_from_slice(b"cmd a=\"1\" b=\"/n\\q\"\0");
    match resolve_tag(&stub_for(49, &payload)) {
        ResolvedTag::GenCommand(tag) => {
            assert!(tag.type_movie);
            assert!(tag.type_graphics);
            assert!(!tag.type_button);
            assert_eq!(tag.depth, 3);
            assert!(tag.flag_loop);
            assert!(!tag.flag_play_once);
            assert_eq!(tag.frame_num, 9);
            assert_eq!(tag.command, "cmd");
            assert_eq!(tag.parameter_names, vec!["a", "b"]);
            assert_eq!(tag.command_values, vec!["1", "\nq"]);
            assert_eq!(tag.get_command_string(), "cmd a=\"1\" b=\"/nq\" ");
        }
        other => panic!("expected GenCommand, got {other:?}"),
    }
}

#[test]
fn font_ref_enable_debugger_script_limits() {
    let mut payload: Vec<u8> = vec![0x34, 0x12];
    payload.extend_from_slice(b"f.ttf\0");
    match resolve_tag(&stub_for(52, &payload)) {
        ResolvedTag::FontRef(tag) => {
            assert_eq!(tag.font_id, 0x1234);
            assert_eq!(tag.font_file_name, "f.ttf");
        }
        other => panic!("expected FontRef, got {other:?}"),
    }

    let mut payload: Vec<u8> = vec![0x05, 0x00];
    payload.extend_from_slice(b"hash\0");
    match resolve_tag(&stub_for(58, &payload)) {
        ResolvedTag::EnableDebugger(tag) => {
            assert_eq!(tag.reserved, 5);
            assert_eq!(tag.password_hash.as_deref(), Some("hash"));
        }
        other => panic!("expected EnableDebugger, got {other:?}"),
    }
    match resolve_tag(&stub_for(58, &[])) {
        ResolvedTag::EnableDebugger(tag) => {
            assert_eq!(tag.reserved, 0);
            assert!(tag.password_hash.is_none());
        }
        other => panic!("expected EnableDebugger, got {other:?}"),
    }

    match resolve_tag(&stub_for(65, &[0x64, 0x00, 0x0f, 0x00])) {
        ResolvedTag::ScriptLimits(tag) => {
            assert_eq!(tag.max_recursion_depth, 100);
            assert_eq!(tag.script_timeout_seconds, 15);
        }
        other => panic!("expected ScriptLimits, got {other:?}"),
    }
}

#[test]
fn file_attributes_bit_fields() {
    // 01011010: directBlit, hasMetadata, AS3, swfRelativeUrls.
    // 10000000: brokerProductManager then reserved zeros.
    let stub = stub_for(69, &[0x5a, 0x80, 0x00, 0x00]);
    match resolve_tag(&stub) {
        ResolvedTag::FileAttributes(tag) => {
            assert!(!tag.reserved_a);
            assert!(tag.use_direct_blit);
            assert!(!tag.use_gpu);
            assert!(tag.has_metadata);
            assert!(tag.action_script3);
            assert!(!tag.no_cross_domain_cache);
            assert!(tag.swf_relative_urls);
            assert!(!tag.use_network);
            assert!(tag.broker_product_manager);
            assert!(!tag.broker_local_connection);
            assert_eq!(tag.reserved_c, 0);
            assert!(tag.tag.remaining_data.is_none());
        }
        other => panic!("expected FileAttributes, got {other:?}"),
    }
}

#[test]
fn do_abc_and_do_abc2_decode_payload() {
    let abc_bytes = minimal_abc_bytes();
    let decoded_check = ash_abc_core::structured::decode_abc(&abc_bytes);
    assert!(decoded_check.is_ok(), "{:?}", decoded_check.err());

    match resolve_tag(&stub_for(72, &abc_bytes)) {
        ResolvedTag::DoAbc(tag) => {
            assert_eq!(tag.abc_data.get_range_data(), abc_bytes);
            let decoded = tag.abc.expect("decoded abc");
            assert_eq!(decoded.methods.len(), 1);
            assert_eq!(decoded.minor, 16);
            assert_eq!(decoded.major, 46);
        }
        other => panic!("expected DoAbc, got {other:?}"),
    }

    let mut payload: Vec<u8> = 1u32.to_le_bytes().to_vec();
    payload.extend_from_slice(b"test\0");
    payload.extend_from_slice(&abc_bytes);
    match resolve_tag(&stub_for(82, &payload)) {
        ResolvedTag::DoAbc2(tag) => {
            assert_eq!(tag.flags, 1);
            assert_eq!(tag.name, "test");
            assert_eq!(tag.abc_data.get_range_data(), abc_bytes);
            assert!(tag.abc.is_some());
            assert_eq!(tag.get_name_properties()["nm"], "test");
        }
        other => panic!("expected DoAbc2, got {other:?}"),
    }

    // Garbage ABC payload falls back to the error stub.
    assert!(matches!(
        resolve_tag(&stub_for(72, &[9, 9, 9])),
        ResolvedTag::Error(_)
    ));
}

#[test]
fn scaling_grid_and_binary_data() {
    let mut payload: Vec<u8> = vec![0x09, 0x00];
    payload.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    match resolve_tag(&stub_for(78, &payload)) {
        ResolvedTag::DefineScalingGrid(tag) => {
            assert_eq!(tag.character_id, 9);
            assert_eq!(tag.splitter.x_min, 1);
            assert_eq!(tag.splitter.y_max, 3);
            assert_eq!(tag.splitter.nbits, 5);
        }
        other => panic!("expected DefineScalingGrid, got {other:?}"),
    }

    let mut payload: Vec<u8> = vec![0x0b, 0x00];
    payload.extend_from_slice(&0u32.to_le_bytes());
    payload.extend_from_slice(&[1, 2, 3]);
    match resolve_tag(&stub_for(87, &payload)) {
        ResolvedTag::DefineBinaryData(mut tag) => {
            assert_eq!(tag.character_id, 11);
            assert_eq!(tag.reserved, 0);
            assert_eq!(tag.binary_data.get_range_data(), vec![1, 2, 3]);
            assert_eq!(tag.display_name(), "DefineBinaryData (11)");
            tag.set_class_names(vec!["a".to_string(), "a".to_string(), "b".to_string()]);
            assert_eq!(tag.get_class_names(), vec!["a", "b"]);
        }
        other => panic!("expected DefineBinaryData, got {other:?}"),
    }
}

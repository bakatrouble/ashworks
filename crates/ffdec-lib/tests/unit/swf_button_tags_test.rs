// SPDX-License-Identifier: LGPL-3.0-or-later
//! DefineButtonSound,
//! DefineButtonCxform, CharacterSet, DoAction,
//! ProductInfo/SerialNumber (id 41 version gate),
//! CXFORM/CXFORMWITHALPHA types.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::define_button_sound_tag::DefineButtonSoundTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag, resolve_tag_with_version};
use ffdec_lib::flash::tags::tag_stub::TagStub;
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::cxform::Cxform;
use ffdec_lib::flash::types::cxform_with_alpha::CxformWithAlpha;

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
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_button_sound_conditional_infos() {
    // buttonId 5, char0 0 (no info), char1 7 with
    // SOUNDINFO (noMultiple+loops+inPoint: bits
    // 00 reserved, 0 stop, 1 noMultiple, 0 env,
    // 1 loops, 0 out, 1 in = 0x15), inPoint
    // 0x01020304, loopCount 9, char2 0, char3 11
    // with all-zero SOUNDINFO byte.
    let mut payload: Vec<u8> = vec![0x05, 0x00, 0x00, 0x00, 0x07, 0x00, 0x15];
    payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
    payload.extend_from_slice(&9u16.to_le_bytes());
    payload.extend_from_slice(&[0x00, 0x00, 0x0b, 0x00, 0x00]);
    match resolve_tag(&stub_for(17, &payload)) {
        ResolvedTag::DefineButtonSound(mut tag) => {
            assert_button_sound_fields(&tag);
            assert!(tag.remove_character(7));
            assert_eq!(tag.button_sound_char1, 0);
            assert!(tag.button_sound_info1.is_none());
            assert!(tag.tag.is_modified());
            assert!(tag.replace_character(11, 12));
            assert_eq!(tag.button_sound_char3, 12);
        }
        other => panic!("expected DefineButtonSound, got {other:?}"),
    }
}

#[expect(clippy::unwrap_used, reason = "char1 info present by construction")]
fn assert_button_sound_fields(tag: &DefineButtonSoundTag) {
    assert_eq!(tag.button_id, 5);
    assert_eq!(tag.button_sound_char0, 0);
    assert!(tag.button_sound_info0.is_none());
    assert_eq!(tag.button_sound_char1, 7);
    let info1 = tag.button_sound_info1.clone().unwrap();
    assert!(info1.sync_no_multiple);
    assert!(info1.has_loops);
    assert!(info1.has_in_point);
    assert_eq!(info1.in_point, 0x0102_0304);
    assert_eq!(info1.loop_count, 9);
    assert!(tag.button_sound_info3.is_some());
    let mut needed: HashSet<i32> = HashSet::new();
    tag.get_needed_characters(&mut needed);
    assert_eq!(needed, HashSet::from([5, 7, 11]));
    assert_eq!(tag.get_name_properties().get("bid"), Some(&"5".to_string()));
}

#[test]
fn define_button_cxform_terms() {
    // buttonId 5; CXFORM: hasAdd=1 hasMult=1
    // Nbits=3, mult (-1, 2, 0), add (1, -2, 3)
    // packed MSB-first = CF A0 73.
    let payload = [0x05, 0x00, 0xcf, 0xa0, 0x73];
    match resolve_tag(&stub_for(23, &payload)) {
        ResolvedTag::DefineButtonCxform(tag) => {
            assert_eq!(tag.button_id, 5);
            assert_cxform_terms(&tag.button_color_transform);
            let mut needed: HashSet<i32> = HashSet::new();
            tag.get_needed_characters(&mut needed);
            assert_eq!(needed, HashSet::from([5]));
        }
        other => panic!("expected DefineButtonCxform, got {other:?}"),
    }
}

#[test]
fn character_set_and_do_action() {
    match resolve_tag(&stub_for(51, &[1, 0, 0, 0])) {
        ResolvedTag::CharacterSet(tag) => {
            assert_eq!(tag.shift_jis, 1);
            assert_eq!(tag.mac_roman, 0);
        }
        other => panic!("expected CharacterSet, got {other:?}"),
    }
    match resolve_tag(&stub_for(12, &[0x96, 0x05, 0x00])) {
        ResolvedTag::DoAction(tag) => {
            assert_eq!(tag.action_bytes.get_range_data(), vec![0x96, 0x05, 0x00]);
            assert_eq!(tag.script_name, "-");
        }
        other => panic!("expected DoAction, got {other:?}"),
    }
}

#[test]
fn id41_version_gate() {
    let mut product: Vec<u8> = Vec::new();
    product.extend_from_slice(&3u32.to_le_bytes());
    product.extend_from_slice(&1u32.to_le_bytes());
    product.extend_from_slice(&[2, 5]);
    product.extend_from_slice(&0x1122_3344u32.to_le_bytes());
    product.extend_from_slice(&0u32.to_le_bytes());
    product.extend_from_slice(&0x5566_7788u32.to_le_bytes());
    product.extend_from_slice(&9u32.to_le_bytes());
    // No SWF context -> ProductInfo (Java null branch).
    match resolve_tag(&stub_for(41, &product)) {
        ResolvedTag::ProductInfo(tag) => {
            assert_eq!(tag.product_id, 3);
            assert_eq!(tag.edition, 1);
            assert_eq!(tag.major_version, 2);
            assert_eq!(tag.minor_version, 5);
            assert_eq!(tag.build_low, 0x1122_3344);
            assert_eq!(tag.compilation_date_low, 0x5566_7788);
            assert_eq!(tag.compilation_date_high, 9);
        }
        other => panic!("expected ProductInfo, got {other:?}"),
    }
    match resolve_tag_with_version(&stub_for(41, &product), Some(7)) {
        ResolvedTag::ProductInfo(_) => {}
        other => panic!("expected ProductInfo at v7, got {other:?}"),
    }
    // v6 -> SerialNumber (nul-terminated string).
    let serial = b"SER123\0";
    match resolve_tag_with_version(&stub_for(41, serial), Some(6)) {
        ResolvedTag::SerialNumber(tag) => {
            assert_eq!(tag.serial_number, "SER123");
        }
        other => panic!("expected SerialNumber at v6, got {other:?}"),
    }
}

#[test]
fn cxform_with_alpha_defaults_and_display() {
    let fresh = CxformWithAlpha::new();
    assert_eq!(fresh.red_mult_term, 256);
    assert_eq!(fresh.get_red_multi(), 256);
    assert_eq!(fresh.get_alpha_add(), 0);
    assert_eq!(
        fresh.to_string(),
        "[colorTransform redAdd=0, greenAdd=0, blueAdd=0, alphaAdd=0, redMulti=256, greenMulti=256, blueMulti=256, alphaMulti=256]"
    );
    let mut with_terms = fresh.clone();
    with_terms.has_mult_terms = true;
    with_terms.red_mult_term = 128;
    assert_eq!(with_terms.get_red_multi(), 128);
    assert_eq!(with_terms.get_green_multi(), 256);
}

fn assert_cxform_terms(cx: &Cxform) {
    assert!(cx.has_add_terms);
    assert!(cx.has_mult_terms);
    assert_eq!(cx.nbits, 3);
    assert_eq!(cx.red_mult_term, -1);
    assert_eq!(cx.green_mult_term, 2);
    assert_eq!(cx.blue_mult_term, 0);
    assert_eq!(cx.red_add_term, 1);
    assert_eq!(cx.green_add_term, -2);
    assert_eq!(cx.blue_add_term, 3);
    assert_eq!(cx.get_red_multi(), -1);
    assert_eq!(cx.get_blue_add(), 3);
    assert_eq!(cx.get_alpha_multi(), 256);
}

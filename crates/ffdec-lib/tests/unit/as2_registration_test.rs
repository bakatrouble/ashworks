// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-89 tests: AS2 registration analysis
//! (`flash/xfl/as2_registration`) over hand-built
//! SWF fixtures (DoInitAction registerClass scans,
//! PlaceObject2 construct/initialize handlers).

use std::collections::{HashMap, HashSet};

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::as2_registration::As2RegistrationAnalysis;
use ffdec_lib::flash::xfl::as2_registration::registration::has_registration;
use ffdec_lib::flash::xfl::component_definition::{ComponentDefinition, ComponentParameter};

#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn tag_bytes(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 63 {
        let word = u32::from(id) << 6 | u32::try_from(payload.len()).unwrap();
        out.extend_from_slice(&word.to_le_bytes()[..2]);
    } else {
        let word = u32::from(id) << 6 | 63;
        out.extend_from_slice(&word.to_le_bytes()[..2]);
        out.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn swf_bytes(version: u8, tags: &[Vec<u8>]) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(version);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    for tag in tags {
        data.extend_from_slice(tag);
    }
    data.extend_from_slice(&tag_bytes(0, &[]));
    let file_size = u32::try_from(data.len()).expect("tiny fixture");
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    data
}

#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn push_str(text: &str) -> Vec<u8> {
    // Push (0x96), UI16 body length, type 0 (string).
    let mut out = vec![0x96, u8::try_from(text.len() + 2).expect("tiny"), 0, 0];
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    out
}

fn push_int(value: i32) -> Vec<u8> {
    // Push type 7 (int32).
    let mut out = vec![0x96, 5, 0, 7];
    out.extend_from_slice(&value.to_le_bytes());
    out
}

/// GetVariable (0x1C): the name is a stack operand.
fn get_variable(name: &str) -> Vec<u8> {
    let mut out = push_str(name);
    out.push(0x1C);
    out
}

fn do_init_action(sprite_id: u16, actions: &[u8]) -> Vec<u8> {
    let mut payload = sprite_id.to_le_bytes().to_vec();
    payload.extend_from_slice(actions);
    tag_bytes(59, &payload)
}

fn button_definition() -> ComponentDefinition {
    ComponentDefinition {
        export_name: "Button".to_string(),
        class_name: "mx.controls.Button".to_string(),
        parameters: vec![
            ComponentParameter {
                id: "label".to_string(),
                parameter_type: "String".to_string(),
                default_value: String::new(),
                attributes: std::collections::BTreeMap::new(),
            },
            ComponentParameter {
                id: "count".to_string(),
                parameter_type: "Number".to_string(),
                default_value: String::new(),
                attributes: std::collections::BTreeMap::new(),
            },
            ComponentParameter {
                id: "items".to_string(),
                parameter_type: "Array".to_string(),
                default_value: String::new(),
                attributes: std::collections::BTreeMap::new(),
            },
        ],
        ..ComponentDefinition::default()
    }
}

/// `Object.registerClass("Button", mx.controls.Button)`
/// with the target built as a GetVariable/GetMember chain.
fn registration_script(export_name: &str) -> Vec<u8> {
    // CallMethod stack (bottom to top): args in
    // reverse order, arg count, script object,
    // method name (FFDec pops in list order).
    let mut code = Vec::new();
    code.extend(get_variable("mx"));
    code.extend(push_str("controls"));
    code.push(0x4E); // GetMember
    code.extend(push_str("Button"));
    code.push(0x4E); // GetMember
    code.extend(push_str(export_name));
    code.extend(push_int(2));
    code.extend(get_variable("Object"));
    code.extend(push_str("registerClass"));
    code.push(0x52); // CallMethod
    code.push(0);
    code
}

/// `Object.registerClass("Button", eval("mx.controls.Button"))`.
fn registration_eval_script() -> Vec<u8> {
    let mut code = Vec::new();
    code.extend(push_str("mx.controls.Button"));
    code.extend(push_int(1));
    code.extend(push_str("eval"));
    code.push(0x3D); // CallFunction
    code.extend(push_str("Button"));
    code.extend(push_int(2));
    code.extend(get_variable("Object"));
    code.extend(push_str("registerClass"));
    code.push(0x52); // CallMethod
    code.push(0);
    code
}

#[test]
fn has_registration_member_chain() {
    let definition = button_definition();
    let swf = Swf::from_bytes(&swf_bytes(
        8,
        &[do_init_action(5, &registration_script("Button"))],
    ))
    .expect("fixture swf");
    assert!(has_registration(&swf, 5, &definition));
    assert!(!has_registration(&swf, 9, &definition));
    let wrong_export = Swf::from_bytes(&swf_bytes(
        8,
        &[do_init_action(5, &registration_script("CheckBox"))],
    ))
    .expect("fixture swf");
    assert!(!has_registration(&wrong_export, 5, &definition));
}

#[test]
fn has_registration_eval_target() {
    let definition = button_definition();
    let swf = Swf::from_bytes(&swf_bytes(
        8,
        &[do_init_action(5, &registration_eval_script())],
    ))
    .expect("fixture swf");
    assert!(has_registration(&swf, 5, &definition));
}

fn place_with_clip_actions(character_id: u16, records_payload: &[u8]) -> Vec<u8> {
    // PlaceObject2: hasClipActions|hasName|hasCharacter (0xA2),
    // depth 1, character, name "comp", CLIPACTIONS header
    // (reserved UI16 + allEventFlags UI16) + records payload.
    let mut payload = vec![0xA2, 1, 0];
    payload.extend_from_slice(&character_id.to_le_bytes());
    payload.extend_from_slice(b"comp\0");
    payload.extend_from_slice(&[0, 0, 0, 0]);
    payload.extend_from_slice(records_payload);
    tag_bytes(26, &payload)
}

/// One v5 record: flags UI16, size UI32, action bytes;
/// followed by the clear-flags terminator.
#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn record_v5(flags: [u8; 2], actions: &[u8]) -> Vec<u8> {
    let mut out = flags.to_vec();
    out.extend_from_slice(&u32::try_from(actions.len()).expect("tiny").to_le_bytes());
    out.extend_from_slice(actions);
    out.extend_from_slice(&[0, 0]);
    out
}

fn parameter_script() -> Vec<u8> {
    // SetVariable pops value (top) then name.
    // InitArray pops the count (top) then items
    // in list order (pushed reversed).
    let mut code = Vec::new();
    code.extend(push_str("label"));
    code.extend(push_str("Hello"));
    code.push(0x1D); // SetVariable
    code.extend(push_str("count"));
    code.extend(push_int(42));
    code.push(0x1D);
    code.extend(push_str("items"));
    code.extend(push_str("b"));
    code.extend(push_str("a"));
    code.extend(push_int(2));
    code.push(0x42); // InitArray
    code.push(0x1D);
    code.push(0);
    code
}

#[test]
fn analyze_extracts_literal_parameters() {
    let definition = std::sync::Arc::new(button_definition());
    // initialize-only record (15th flag bit -> [0x00, 0x02]).
    let place = place_with_clip_actions(5, &record_v5([0x00, 0x02], &parameter_script()));
    let swf = Swf::from_bytes(&swf_bytes(5, &[place])).expect("fixture swf");
    let mut components = HashMap::new();
    components.insert(5, definition);
    let mut analysis = As2RegistrationAnalysis::new(components, HashSet::new(), HashSet::new());
    assert!(analysis.analyze(&swf));
    let key = (-1, 0, 0);
    assert!(analysis.is_consumed_clip_action(&key));
    assert_eq!(
        analysis.initializer_for(&key),
        Some(
            [
                ("label".to_string(), "Hello".to_string()),
                ("count".to_string(), "42".to_string()),
                ("items".to_string(), "a,b".to_string()),
            ]
            .as_slice()
        )
    );
}

#[test]
fn analyze_legacy_empty_initialize_consumed() {
    // Legacy asset (no component definition): an
    // initialize handler with only End is consumed
    // with empty values; a non-empty one is not.
    let empty_place = place_with_clip_actions(7, &record_v5([0x00, 0x02], &[0]));
    let swf = Swf::from_bytes(&swf_bytes(5, &[empty_place])).expect("fixture swf");
    let mut analysis =
        As2RegistrationAnalysis::new(HashMap::new(), HashSet::from([7]), HashSet::new());
    assert!(analysis.analyze(&swf));
    assert!(analysis.is_consumed_clip_action(&(-1, 0, 0)));
    assert_eq!(analysis.initializer_for(&(-1, 0, 0)), Some(&[][..]));

    let nonempty_place = place_with_clip_actions(7, &record_v5([0x00, 0x02], &parameter_script()));
    let swf = Swf::from_bytes(&swf_bytes(5, &[nonempty_place])).expect("fixture swf");
    let mut analysis =
        As2RegistrationAnalysis::new(HashMap::new(), HashSet::from([7]), HashSet::new());
    assert!(analysis.analyze(&swf));
    assert!(!analysis.is_consumed_clip_action(&(-1, 0, 0)));
}

#[test]
fn analyze_mixed_construct_initialize_aborts() {
    // v6 record: initialize base flag + construct
    // tail bit (0x04). On a component instance the
    // mixed handler aborts the whole analysis.
    let mut records = vec![0x00, 0x00, 0x00, 0x02, 0x04, 0x00];
    records.extend_from_slice(&1u32.to_le_bytes());
    records.push(0);
    records.extend_from_slice(&[0, 0]);
    let place = place_with_clip_actions(5, &records);
    let swf = Swf::from_bytes(&swf_bytes(6, &[place])).expect("fixture swf");
    let mut components = HashMap::new();
    components.insert(5, std::sync::Arc::new(button_definition()));
    let mut analysis = As2RegistrationAnalysis::new(components, HashSet::new(), HashSet::new());
    assert!(!analysis.analyze(&swf));
}

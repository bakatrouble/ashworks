//! `check` AVM1 collection: every action
//! source (DoAction, DoInitAction, button
//! actions, placement clip actions, sprite
//! recursion) reports code kind + block/body
//! counts, and AVM1 failures ride the additive
//! `avm1-body-errors` status without touching
//! the ABC statuses.

use std::process::ExitCode;

use crate::fixtures::{
    doabc_tag, file_attributes_as3, fixture_abc, swf_with_abc, swf_with_tags, swf_without_abc,
    tag_bytes, temp_dir,
};
use crate::{json_line, run, write_swf};

/// Push "hi"; Trace; End.
fn valid_actions() -> Vec<u8> {
    vec![0x96, 4, 0, 0, b'h', b'i', 0, 0x26, 0]
}

fn do_action_tag(actions: &[u8]) -> Vec<u8> {
    tag_bytes(12, actions)
}

fn do_init_action_tag(sprite_id: u16, actions: &[u8]) -> Vec<u8> {
    let mut payload = sprite_id.to_le_bytes().to_vec();
    payload.extend_from_slice(actions);
    tag_bytes(59, &payload)
}

fn define_sprite_tag(sub_tags: &[Vec<u8>]) -> Vec<u8> {
    let mut payload = 7_u16.to_le_bytes().to_vec();
    payload.extend_from_slice(&1_u16.to_le_bytes());
    for sub in sub_tags {
        payload.extend_from_slice(sub);
    }
    payload.extend_from_slice(&tag_bytes(0, &[]));
    tag_bytes(39, &payload)
}

fn define_button_tag(actions: &[u8]) -> Vec<u8> {
    let mut payload = 5_u16.to_le_bytes().to_vec();
    payload.push(0); // zero button records
    payload.extend_from_slice(actions);
    tag_bytes(7, &payload)
}

fn define_button2_tag(actions: &[u8]) -> Vec<u8> {
    let mut payload = 5_u16.to_le_bytes().to_vec();
    payload.push(0); // reserved + trackAsMenu
    payload.extend_from_slice(&6_u16.to_le_bytes()); // action offset
    payload.push(0); // zero button records
    payload.extend_from_slice(&0_u16.to_le_bytes()); // cond size 0 = last
    payload.extend_from_slice(&[0x04, 0x00]); // cond bits (press)
    payload.extend_from_slice(actions);
    tag_bytes(34, &payload)
}

/// CLIPACTIONS payload for one load record:
/// reserved, all-event flags (16 base bits +
/// the v6+ 16-bit tail the port reader leaves
/// in the records blob), one record, terminator.
fn clip_actions_payload(actions: &[u8]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&0_u16.to_le_bytes());
    payload.extend_from_slice(&[0x01, 0x00]); // all flags: load
    payload.extend_from_slice(&[0x00, 0x00]); // flags tail
    payload.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]); // record flags
    let size = u32::try_from(actions.len()).unwrap();
    payload.extend_from_slice(&size.to_le_bytes());
    payload.extend_from_slice(actions);
    payload.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]); // terminator
    payload
}

fn place_object2_tag(actions: &[u8]) -> Vec<u8> {
    let mut payload = vec![0x80]; // hasClipActions
    payload.extend_from_slice(&1_u16.to_le_bytes());
    payload.extend_from_slice(&clip_actions_payload(actions));
    tag_bytes(26, &payload)
}

fn place_object3_tag(actions: &[u8]) -> Vec<u8> {
    let mut payload = vec![0x80, 0x00]; // hasClipActions + 15 zero bits
    payload.extend_from_slice(&1_u16.to_le_bytes());
    payload.extend_from_slice(&clip_actions_payload(actions));
    tag_bytes(70, &payload)
}

fn check_file(dir: &std::path::Path, name: &str, bytes: &[u8]) -> (ExitCode, serde_json::Value) {
    let path = write_swf(dir, name, bytes);
    let path_str = path.display().to_string();
    let (code, stdout, stderr) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr} stdout: {stdout}");
    (code, json_line(&stdout))
}

fn assert_avm1_only(json: &serde_json::Value, blocks: usize, bodies: usize) {
    assert_eq!(json["status"], "no-abc", "{json:?}");
    assert_eq!(json["code_kind"], "avm1-only", "{json:?}");
    assert_eq!(json["bodies"], 0, "{json:?}");
    assert_eq!(json["avm1_blocks"], blocks, "{json:?}");
    assert_eq!(json["avm1_bodies"], bodies, "{json:?}");
    assert_eq!(json["avm1_failures"], serde_json::json!([]), "{json:?}");
    assert_eq!(json["failures"], serde_json::json!([]), "{json:?}");
}

/// MBCharToAscii; PrevFrame; unknown 0x5D;
/// SetTarget2. This malformed stream fails
/// AS2 conversion; `check` must isolate it as
/// one typed AVM1 body failure.
fn broken_actions() -> Vec<u8> {
    vec![0x36, 0x05, 0x5D, 0x20]
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one scenario: json+human assertions"
)]
fn check_avm1_body_failure_status_and_isolation() {
    let dir = temp_dir("check-avm1-broken");
    let bytes = swf_with_tags(&[do_action_tag(&broken_actions())]);
    let path = write_swf(&dir, "broken.swf", &bytes);
    let path_str = path.display().to_string();
    let (code, stdout, stderr) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    let json = json_line(&stdout);
    assert_eq!(json["status"], "avm1-body-errors", "{json:?}");
    assert_eq!(json["code_kind"], "avm1-only", "{json:?}");
    assert_eq!(json["avm1_blocks"], 1, "{json:?}");
    assert_eq!(json["avm1_bodies"], 1, "{json:?}");
    assert_eq!(json["failures"], serde_json::json!([]), "{json:?}");
    let failures = json["avm1_failures"].as_array().expect("avm1 failures");
    assert_eq!(failures.len(), 1, "{json:?}");
    assert_eq!(failures[0]["block"], 0, "{json:?}");
    assert_eq!(failures[0]["body"], 0, "{json:?}");
    assert_eq!(failures[0]["tag"], "DoAction", "{json:?}");
    let error = failures[0]["error"].as_str().expect("failure error text");
    assert!(
        error.contains("AVM1 body 0 of DoAction failed to decompile"),
        "{json:?}"
    );
    assert!(!error.starts_with("panic:"), "{json:?}");

    let (code, stdout, _) = run(&["check", &path_str]);
    assert_eq!(code, ExitCode::from(1));
    assert!(stdout.contains("check: avm1-body-errors"), "{stdout:?}");
    assert!(stdout.contains("avm1_failures=1"), "{stdout:?}");
    assert!(
        stdout.contains("first-error=avm1 0 (DoAction) body 0:"),
        "{stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_avm1_failure_with_ok_abc_is_avm1_body_errors() {
    let dir = temp_dir("check-avm1-broken-with-abc");
    let mut tags = vec![file_attributes_as3(), doabc_tag(&fixture_abc(false))];
    tags.push(do_action_tag(&broken_actions()));
    let bytes = swf_with_tags(&tags);
    let path = write_swf(&dir, "broken-with-abc.swf", &bytes);
    let (code, stdout, _) = run(&["check", &path.display().to_string(), "--json"]);
    assert_eq!(code, ExitCode::from(1));
    let json = json_line(&stdout);
    assert_eq!(json["status"], "avm1-body-errors", "{json:?}");
    assert_eq!(json["code_kind"], "both", "{json:?}");
    assert_eq!(json["bodies"], 3, "{json:?}");
    assert_eq!(json["failures"], serde_json::json!([]), "{json:?}");
    assert_eq!(
        json["avm1_failures"].as_array().map_or(0, Vec::len),
        1,
        "{json:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_both_failures_keep_body_errors_status() {
    let dir = temp_dir("check-avm1-and-abc-broken");
    let mut tags = vec![file_attributes_as3(), doabc_tag(&fixture_abc(true))];
    tags.push(do_action_tag(&broken_actions()));
    let bytes = swf_with_tags(&tags);
    let path = write_swf(&dir, "both-broken.swf", &bytes);
    let (code, stdout, _) = run(&["check", &path.display().to_string(), "--json"]);
    assert_eq!(code, ExitCode::from(1));
    let json = json_line(&stdout);
    assert_eq!(json["status"], "body-errors", "{json:?}");
    assert_eq!(
        json["failures"].as_array().map_or(0, Vec::len),
        1,
        "{json:?}"
    );
    assert_eq!(
        json["avm1_failures"].as_array().map_or(0, Vec::len),
        1,
        "{json:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_do_action_avm1_only() {
    let dir = temp_dir("check-avm1-doaction");
    let bytes = swf_with_tags(&[do_action_tag(&valid_actions())]);
    let (_, json) = check_file(&dir, "doaction.swf", &bytes);
    assert_avm1_only(&json, 1, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_do_init_action_avm1_only() {
    let dir = temp_dir("check-avm1-doinit");
    let bytes = swf_with_tags(&[do_init_action_tag(7, &valid_actions())]);
    let (_, json) = check_file(&dir, "doinit.swf", &bytes);
    assert_avm1_only(&json, 1, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_define_button_avm1_only() {
    let dir = temp_dir("check-avm1-button1");
    let bytes = swf_with_tags(&[define_button_tag(&valid_actions())]);
    let (_, json) = check_file(&dir, "button.swf", &bytes);
    assert_avm1_only(&json, 1, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_define_button2_avm1_only() {
    let dir = temp_dir("check-avm1-button2");
    let bytes = swf_with_tags(&[define_button2_tag(&valid_actions())]);
    let (_, json) = check_file(&dir, "button2.swf", &bytes);
    assert_avm1_only(&json, 1, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_place_object2_clip_avm1_only() {
    let dir = temp_dir("check-avm1-place2");
    let bytes = swf_with_tags(&[place_object2_tag(&valid_actions())]);
    let (_, json) = check_file(&dir, "place2.swf", &bytes);
    assert_avm1_only(&json, 1, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_place_object3_clip_avm1_only() {
    let dir = temp_dir("check-avm1-place3");
    let bytes = swf_with_tags(&[place_object3_tag(&valid_actions())]);
    let (_, json) = check_file(&dir, "place3.swf", &bytes);
    assert_avm1_only(&json, 1, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_sprite_recursion_collects_nested_blocks() {
    let dir = temp_dir("check-avm1-sprite");
    let sprite = define_sprite_tag(&[
        do_action_tag(&valid_actions()),
        place_object2_tag(&valid_actions()),
    ]);
    let bytes = swf_with_tags(&[do_init_action_tag(7, &valid_actions()), sprite]);
    let (_, json) = check_file(&dir, "sprite.swf", &bytes);
    assert_avm1_only(&json, 3, 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_code_kind_both_and_avm2_only_and_no_code() {
    let dir = temp_dir("check-avm1-kinds");
    // both: ABC fixture plus a DoAction.
    let mut tags = vec![file_attributes_as3(), doabc_tag(&fixture_abc(false))];
    tags.push(do_action_tag(&valid_actions()));
    let bytes = swf_with_tags(&tags);
    let (_, json) = check_file(&dir, "both.swf", &bytes);
    assert_eq!(json["status"], "ok", "{json:?}");
    assert_eq!(json["code_kind"], "both", "{json:?}");
    assert_eq!(json["bodies"], 3, "{json:?}");
    assert_eq!(json["avm1_blocks"], 1, "{json:?}");
    assert_eq!(json["avm1_bodies"], 1, "{json:?}");

    // avm2-only: the plain ABC fixture.
    let (_, json) = check_file(&dir, "abc.swf", &swf_with_abc(false));
    assert_eq!(json["status"], "ok", "{json:?}");
    assert_eq!(json["code_kind"], "avm2-only", "{json:?}");
    assert_eq!(json["avm1_blocks"], 0, "{json:?}");
    assert_eq!(json["avm1_bodies"], 0, "{json:?}");

    // no-code: container without any action tag.
    let (_, json) = check_file(&dir, "none.swf", &swf_without_abc());
    assert_eq!(json["status"], "no-abc", "{json:?}");
    assert_eq!(json["code_kind"], "no-code", "{json:?}");
    assert_eq!(json["avm1_blocks"], 0, "{json:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_empty_do_action_is_no_code() {
    let dir = temp_dir("check-avm1-empty");
    let bytes = swf_with_tags(&[do_action_tag(&[0])]);
    let (_, json) = check_file(&dir, "empty.swf", &bytes);
    assert_eq!(json["status"], "no-abc", "{json:?}");
    assert_eq!(json["code_kind"], "no-code", "{json:?}");
    assert_eq!(json["avm1_blocks"], 0, "{json:?}");
    assert_eq!(json["avm1_bodies"], 0, "{json:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_avm1_human_summary_carries_kind_and_counts() {
    let dir = temp_dir("check-avm1-human");
    let bytes = swf_with_tags(&[do_action_tag(&valid_actions())]);
    let path = write_swf(&dir, "human.swf", &bytes);
    let (code, stdout, _) = run(&["check", &path.display().to_string()]);
    assert_eq!(code, ExitCode::SUCCESS);
    assert!(stdout.contains("check: no-abc"), "{stdout:?}");
    assert!(stdout.contains("code_kind=avm1-only"), "{stdout:?}");
    assert!(stdout.contains("avm1_blocks=1"), "{stdout:?}");
    assert!(stdout.contains("avm1_bodies=1"), "{stdout:?}");
    assert!(stdout.contains("avm1_failures=0"), "{stdout:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

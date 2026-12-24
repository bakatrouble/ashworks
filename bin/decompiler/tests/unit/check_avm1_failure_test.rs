// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check` AVM1 typed-failure isolation: a body
//! whose AS2 conversion fails typed (script seam
//! returns `None`) rides the additive
//! `avm1-body-errors` status without touching the
//! ABC statuses, in the JSON and human summaries.

use std::process::ExitCode;

use crate::fixtures::{
    doabc_tag, file_attributes_as3, fixture_abc, swf_with_tags, tag_bytes, temp_dir,
};
use crate::{json_line, run, write_swf};

fn do_action_tag(actions: &[u8]) -> Vec<u8> {
    tag_bytes(12, actions)
}

/// Minimized malformed-container body (from the
/// `graph_oob_regression_test` corpus minimization:
/// reader list ends with a DefineFunction of header
/// 13 and declared body size 1 whose body is a lone
/// End renumbered to a 5-byte deobfuscate jump, so
/// the container end lands inside that jump).
/// Conversion fails typed (`None` at the script
/// seam); `check` must isolate it as one AVM1
/// body failure without a `panic:` prefix.
fn malformed_container_actions() -> Vec<u8> {
    vec![
        0x89, 0x06, 0x00, 0xd5, 0x48, 0x8f, 0x02, 0x03, 0x00, 0x96, 0x02, 0x00, 0x05, 0x00, 0x9d,
        0x02, 0x00, 0x05, 0x00, 0x88, 0x01, 0x02, 0x03, 0x00, 0x96, 0x02, 0x00, 0x05, 0x00, 0x9d,
        0x05, 0x00, 0x96, 0x02, 0x00, 0x05, 0x00, 0x9d, 0x02, 0x00, 0x05, 0x00, 0x99, 0x02, 0x00,
        0x0e, 0x00, 0x88, 0x07, 0x00, 0x01, 0x00, 0x02, 0x01, 0x00, 0x01, 0x00, 0x9b, 0x9d, 0x02,
        0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00,
    ]
}

fn assert_one_typed_avm1_failure(json: &serde_json::Value) {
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
}

#[test]
fn check_avm1_body_failure_status_and_isolation() {
    let dir = temp_dir("check-avm1-malformed-container");
    let bytes = swf_with_tags(&[do_action_tag(&malformed_container_actions())]);
    let path = write_swf(&dir, "malformed-container.swf", &bytes);
    let path_str = path.display().to_string();
    let (code, stdout, stderr) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    let json = json_line(&stdout);
    assert_eq!(json["status"], "avm1-body-errors", "{json:?}");
    assert_eq!(json["code_kind"], "avm1-only", "{json:?}");
    assert_eq!(json["avm1_blocks"], 1, "{json:?}");
    assert_eq!(json["avm1_bodies"], 1, "{json:?}");
    assert_eq!(json["failures"], serde_json::json!([]), "{json:?}");
    assert_one_typed_avm1_failure(&json);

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
    let dir = temp_dir("check-avm1-malformed-with-abc");
    let mut tags = vec![file_attributes_as3(), doabc_tag(&fixture_abc(false))];
    tags.push(do_action_tag(&malformed_container_actions()));
    let bytes = swf_with_tags(&tags);
    let path = write_swf(&dir, "malformed-with-abc.swf", &bytes);
    let (code, stdout, _) = run(&["check", &path.display().to_string(), "--json"]);
    assert_eq!(code, ExitCode::from(1));
    let json = json_line(&stdout);
    assert_eq!(json["status"], "avm1-body-errors", "{json:?}");
    assert_eq!(json["code_kind"], "both", "{json:?}");
    assert_eq!(json["bodies"], 3, "{json:?}");
    assert_eq!(json["failures"], serde_json::json!([]), "{json:?}");
    assert_one_typed_avm1_failure(&json);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_both_failures_keep_body_errors_status() {
    let dir = temp_dir("check-avm1-and-abc-malformed");
    let mut tags = vec![file_attributes_as3(), doabc_tag(&fixture_abc(true))];
    tags.push(do_action_tag(&malformed_container_actions()));
    let bytes = swf_with_tags(&tags);
    let path = write_swf(&dir, "both-malformed.swf", &bytes);
    let (code, stdout, _) = run(&["check", &path.display().to_string(), "--json"]);
    assert_eq!(code, ExitCode::from(1));
    let json = json_line(&stdout);
    assert_eq!(json["status"], "body-errors", "{json:?}");
    assert_eq!(
        json["failures"].as_array().map_or(0, Vec::len),
        1,
        "{json:?}"
    );
    assert_one_typed_avm1_failure(&json);
    let _ = std::fs::remove_dir_all(&dir);
}

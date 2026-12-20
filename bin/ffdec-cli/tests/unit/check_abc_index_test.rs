// SPDX-License-Identifier: LGPL-3.0-or-later
//! `check` ABC block identity: body/decode
//! failures carry the ABC block index and tag
//! name, and zero-length ABC blocks (empty
//! decoys) contribute no bodies and no failures.

use std::process::ExitCode;

use crate::fixtures::{
    doabc_tag, doabc2_tag, file_attributes_as3, fixture_abc, swf_with_tags, tag_bytes, temp_dir,
};
use crate::{json_line, run, write_swf};

/// DoABC2 payload of flags + name with no ABC
/// bytes after it.
fn doabc2_header_only_tag() -> Vec<u8> {
    tag_bytes(82, &[0, 0, 0, 0, b'x', 0])
}

#[test]
fn check_multi_abc_failure_carries_index_and_tag() {
    let dir = temp_dir("check-multi-abc");
    let bytes = swf_with_tags(&[
        file_attributes_as3(),
        doabc_tag(&fixture_abc(false)),
        doabc2_tag(&fixture_abc(true), "broken"),
    ]);
    let path = write_swf(&dir, "multi.swf", &bytes);
    let path_str = path.display().to_string();

    let (code, stdout, stderr) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    let json = json_line(&stdout);
    assert_eq!(json["status"], "body-errors", "{json:?}");
    assert_eq!(json["bodies"], 6, "{json:?}");
    let failures = json["failures"].as_array().expect("failures array");
    assert_eq!(failures.len(), 1, "{json:?}");
    assert_eq!(failures[0]["abc_index"], 1, "{json:?}");
    assert_eq!(failures[0]["abc_tag"], "DoABC2", "{json:?}");
    assert_eq!(failures[0]["body"], 1, "{json:?}");
    assert_eq!(failures[0]["method"], 1, "{json:?}");

    let (code, stdout, _) = run(&["check", &path_str]);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        stdout.contains("first-error=abc 1 (DoABC2) body 1 method 1:"),
        "{stdout:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_empty_abc_blocks_skip_but_keep_indexing() {
    let dir = temp_dir("check-empty-abc-blocks");
    let bytes = swf_with_tags(&[
        file_attributes_as3(),
        tag_bytes(82, &[]),
        doabc_tag(&fixture_abc(true)),
        tag_bytes(72, &[]),
        doabc2_header_only_tag(),
    ]);
    let path = write_swf(&dir, "empties.swf", &bytes);
    let path_str = path.display().to_string();

    let (code, stdout, stderr) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::from(1), "stderr: {stderr}");
    let json = json_line(&stdout);
    assert_eq!(json["status"], "body-errors", "{json:?}");
    assert_eq!(json["bodies"], 3, "{json:?}");
    let failures = json["failures"].as_array().expect("failures array");
    assert_eq!(failures.len(), 1, "{json:?}");
    assert_eq!(failures[0]["abc_index"], 1, "{json:?}");
    assert_eq!(failures[0]["abc_tag"], "DoABC", "{json:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_only_empty_abc_blocks_is_no_abc() {
    let dir = temp_dir("check-only-empty-abc");
    let bytes = swf_with_tags(&[
        file_attributes_as3(),
        tag_bytes(82, &[]),
        tag_bytes(72, &[]),
        doabc2_header_only_tag(),
    ]);
    let path = write_swf(&dir, "only-empty.swf", &bytes);
    let path_str = path.display().to_string();

    let (code, stdout, stderr) = run(&["check", &path_str, "--json"]);
    assert_eq!(code, ExitCode::SUCCESS, "stderr: {stderr}");
    let json = json_line(&stdout);
    assert_eq!(json["status"], "no-abc", "{json:?}");
    assert_eq!(json["bodies"], 0, "{json:?}");
    assert_eq!(json["failures"], serde_json::json!([]), "{json:?}");
    assert_eq!(json["warnings"], 0, "{json:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

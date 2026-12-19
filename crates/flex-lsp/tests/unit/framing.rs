//! Framing: headers split across reads, extra headers, and
//! several messages arriving in one chunk.

use serde_json::json;

use crate::harness::{
    decode, did_open, frame_value, initialize, opening, result_for, run_raw, run_slow,
    shutdown_exit,
};

#[test]
fn headers_split_one_byte_at_a_time_still_parse() {
    let mut messages = opening();
    messages.push(did_open(
        "file:///w/T.as",
        "actionscript3",
        "package {\npublic class T {\n}\n}\n",
        1,
    ));
    messages.extend(shutdown_exit());
    let input: String = messages.iter().map(frame_value).collect();
    let (code, bytes) = run_slow(&input);
    assert_eq!(code, 0);
    let output = decode(&bytes);
    assert!(
        result_for(&output, 1).is_some(),
        "initialize answered: {output:?}"
    );
    assert!(result_for(&output, 2).expect("shutdown").is_null());
}

#[test]
fn extra_headers_and_lowercase_content_length_parse() {
    let payload = initialize().to_string();
    let framed = format!(
        "content-length: {}\r\nContent-Type: application/vscode-jsonrpc; charset=utf-8\r\n\r\n{}",
        payload.len(),
        payload
    );
    let tail: String = shutdown_exit().iter().map(frame_value).collect();
    let (code, bytes) = run_raw(&format!("{framed}{tail}"));
    assert_eq!(code, 0);
    let output = decode(&bytes);
    assert!(result_for(&output, 1).is_some(), "got: {output:?}");
}

#[test]
fn many_messages_in_one_chunk_all_answer() {
    let mut messages = opening();
    for id in 10..15 {
        messages.push(json!({"jsonrpc": "2.0", "id": id, "method": "textDocument/hover"}));
    }
    messages.extend(shutdown_exit());
    let input: String = messages.iter().map(frame_value).collect();
    let (code, bytes) = run_raw(&input);
    assert_eq!(code, 0);
    let output = decode(&bytes);
    for id in 10..15 {
        assert!(result_for(&output, id).expect("answer").is_null());
    }
    assert_eq!(output.len(), 7, "initialize + 5 hover + shutdown");
}

#[test]
fn bare_lf_header_line_endings_parse() {
    let payload = initialize().to_string();
    let framed = format!("Content-Length: {}\n\n{}", payload.len(), payload);
    let tail: String = shutdown_exit().iter().map(frame_value).collect();
    let (code, bytes) = run_raw(&format!("{framed}{tail}"));
    assert_eq!(code, 0);
    assert!(result_for(&decode(&bytes), 1).is_some());
}

#[test]
fn truncated_body_ends_session_without_shutdown() {
    let framed = format!("Content-Length: 100\r\n\r\n{}", "{{}}");
    let (code, bytes) = run_raw(&framed);
    assert_eq!(code, 1);
    assert!(bytes.is_empty(), "nothing answered for a truncated body");
}

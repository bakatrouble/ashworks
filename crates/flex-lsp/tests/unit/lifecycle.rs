//! Lifecycle: initialize/initialized/shutdown/exit ordering,
//! exit codes, and unknown-method behavior.

use serde_json::json;

use crate::harness::{
    decode, did_open, error_code_for, initialize, opening, result_for, run_messages, run_raw,
    shutdown_exit,
};

#[test]
fn happy_path_exits_zero_after_shutdown() {
    let mut messages = opening();
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert_eq!(output.len(), 2, "got: {output:?}");

    let init = result_for(&output, 1).expect("initialize result");
    assert_eq!(init["serverInfo"]["name"], "ashworks-lsp");
    assert_eq!(
        init["capabilities"]["positionEncoding"], "utf-16",
        "absent positionEncodings defaults to UTF-16 (explicitly reported)"
    );
    let sync = &init["capabilities"]["textDocumentSync"];
    assert_eq!(sync["openClose"], true);
    assert_eq!(sync["change"], 2, "incremental sync advertised");
    assert_capabilities(init);

    assert!(result_for(&output, 2).expect("shutdown result").is_null());
}

/// Provider capability flags advertised at `initialize`.
fn assert_capabilities(init: &serde_json::Value) {
    assert_eq!(init["capabilities"]["referencesProvider"], true);
    assert_eq!(init["capabilities"]["documentSymbolProvider"], true);
    assert_eq!(
        init["capabilities"]["workspaceSymbolProvider"],
        json!({"resolveProvider": false})
    );
    assert_eq!(
        init["capabilities"]["completionProvider"],
        json!({"triggerCharacters": ["."], "resolveProvider": false})
    );
    assert_eq!(init["capabilities"]["documentFormattingProvider"], true);
    assert_eq!(
        init["capabilities"]["documentRangeFormattingProvider"],
        true
    );
    assert_eq!(
        init["capabilities"]["signatureHelpProvider"],
        json!({"triggerCharacters": ["(", ","], "retriggerCharacters": [","]})
    );
    assert_eq!(
        init["capabilities"]["renameProvider"],
        json!({"prepareProvider": true})
    );
}

#[test]
fn exit_without_shutdown_exits_one() {
    let mut messages = opening();
    messages.push(json!({"jsonrpc": "2.0", "method": "exit"}));
    let (code, _) = run_messages(&messages);
    assert_eq!(code, 1);
}

#[test]
fn eof_without_shutdown_exits_one() {
    let (code, output) = run_messages(&opening());
    assert_eq!(code, 1);
    assert_eq!(output.len(), 1, "only the initialize result");
}

#[test]
fn eof_after_shutdown_exits_zero() {
    let mut messages = opening();
    messages.push(json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}));
    let (code, _) = run_messages(&messages);
    assert_eq!(code, 0);
}

#[test]
fn request_before_initialize_is_not_initialized_error() {
    let messages = vec![json!({
        "jsonrpc": "2.0", "id": 9, "method": "textDocument/hover", "params": {},
    })];
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 1);
    assert_eq!(error_code_for(&output, 9), Some(-32002));
}

#[test]
fn notification_before_initialize_is_dropped() {
    let messages = vec![
        did_open("file:///w/T.as", "actionscript3", "package { }", 1),
        json!({"jsonrpc": "2.0", "method": "exit"}),
    ];
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 1);
    assert!(
        output.is_empty(),
        "dropped notification publishes nothing: {output:?}"
    );
}

#[test]
fn unknown_requests_answer_null() {
    let mut messages = opening();
    messages.push(json!({
        "jsonrpc": "2.0", "id": 7, "method": "textDocument/hover",
        "params": {"textDocument": {"uri": "file:///w/T.as"}, "position": {"line": 0, "character": 0}},
    }));
    messages.push(json!({
        "jsonrpc": "2.0", "id": 8, "method": "textDocument/completion", "params": {},
    }));
    messages.push(json!({
        "jsonrpc": "2.0", "id": 10, "method": "workspace/symbol", "params": {"query": ""},
    }));
    messages.push(json!({
        "jsonrpc": "2.0", "id": "req-1", "method": "textDocument/definition", "params": {},
    }));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    for id in [7, 8] {
        assert!(
            result_for(&output, id)
                .expect("null result present")
                .is_null(),
            "id {id} must answer null"
        );
    }
    // Workspace symbols are implemented: an empty query over no
    // open documents answers an empty array, not null.
    assert_eq!(
        result_for(&output, 10).expect("workspace result"),
        &json!([]),
        "workspace/symbol with no open documents"
    );
    let string_id = output
        .iter()
        .find(|m| m.get("id").and_then(serde_json::Value::as_str) == Some("req-1"))
        .expect("string id echoed");
    assert!(
        string_id["result"].is_null(),
        "string ids echo back: {string_id:?}"
    );
}

#[test]
fn unknown_notifications_are_ignored() {
    let mut messages = opening();
    messages.push(json!({
        "jsonrpc": "2.0", "method": "workspace/didChangeConfiguration",
        "params": {"settings": {}},
    }));
    messages.push(json!({"jsonrpc": "2.0", "id": 99, "result": {"client": "response"}}));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert_eq!(
        output.len(),
        2,
        "only initialize and shutdown answered: {output:?}"
    );
}

#[test]
fn request_after_shutdown_is_invalid_request() {
    let mut messages = opening();
    messages.push(json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}));
    messages.push(json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/hover"}));
    messages.push(json!({"jsonrpc": "2.0", "method": "exit"}));
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "shutdown was received, so exit is clean");
    assert_eq!(error_code_for(&output, 3), Some(-32600));
}

#[test]
fn second_initialize_is_rejected() {
    let messages = vec![
        initialize(),
        json!({"jsonrpc": "2.0", "id": 5, "method": "initialize", "params": {}}),
    ];
    let (_, output) = run_messages(&messages);
    assert_eq!(error_code_for(&output, 5), Some(-32600));
}

#[test]
fn unparsable_payload_answers_parse_error_and_continues() {
    let mut input = crate::harness::frame("{not json");
    input.push_str(&crate::harness::frame_value(&initialize()));
    let (code, bytes) = run_raw(&input);
    assert_eq!(code, 1, "EOF without shutdown");
    let output = decode(&bytes);
    assert_eq!(output.len(), 2, "got: {output:?}");
    assert_eq!(output[0]["error"]["code"], -32700);
    assert!(output[0]["id"].is_null());
    assert!(
        result_for(&output, 1).is_some(),
        "session continues after parse error"
    );
}

#[test]
fn non_object_message_answers_invalid_request() {
    let mut input = crate::harness::frame("[1, 2, 3]");
    input.push_str(&crate::harness::frame_value(&initialize()));
    let (_, bytes) = run_raw(&input);
    let output = decode(&bytes);
    assert_eq!(output[0]["error"]["code"], -32600);
}

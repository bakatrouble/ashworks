//! Shared in-memory session harness: framed requests in, framed
//! responses out, exit code alongside.

use std::io::{BufReader, Cursor, Read};

use serde_json::{Value, json};

/// Frame one payload the way a client would.
pub fn frame(payload: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{}", payload.len(), payload)
}

/// Frame one JSON-RPC message.
pub fn frame_value(message: &Value) -> String {
    frame(&message.to_string())
}

/// Run a raw input stream to EOF/`exit`; returns the server exit
/// code and everything it wrote.
pub fn run_raw(input: &str) -> (u8, Vec<u8>) {
    let mut reader = Cursor::new(input.as_bytes().to_vec());
    let mut writer: Vec<u8> = Vec::new();
    let code = flex_lsp::server::run(&mut reader, &mut writer);
    (code, writer)
}

/// Run messages through the server and decode its output.
pub fn run_messages(messages: &[Value]) -> (u8, Vec<Value>) {
    let input: String = messages.iter().map(frame_value).collect();
    let (code, bytes) = run_raw(&input);
    (code, decode(&bytes))
}

/// A reader that yields one byte per `read` call, so headers and
/// bodies arrive split at every possible boundary.
pub struct SlowReader {
    data: Vec<u8>,
    pos: usize,
}

impl SlowReader {
    pub fn new(data: &[u8]) -> Self {
        Self {
            data: data.to_vec(),
            pos: 0,
        }
    }
}

impl Read for SlowReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.is_empty() || self.pos == self.data.len() {
            return Ok(0);
        }
        out[0] = self.data[self.pos];
        self.pos += 1;
        Ok(1)
    }
}

/// Run raw input arriving one byte at a time.
pub fn run_slow(input: &str) -> (u8, Vec<u8>) {
    let mut reader = BufReader::new(SlowReader::new(input.as_bytes()));
    let mut writer: Vec<u8> = Vec::new();
    let code = flex_lsp::server::run(&mut reader, &mut writer);
    (code, writer)
}

/// Decode every framed message the server wrote.
pub fn decode(bytes: &[u8]) -> Vec<Value> {
    let mut messages = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let header_end = find_subslice(rest, b"\r\n\r\n").expect("framed header terminator");
        let header = std::str::from_utf8(&rest[..header_end]).expect("ascii header");
        let len: usize = header
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.trim()
                    .eq_ignore_ascii_case("Content-Length")
                    .then(|| value.trim().parse().ok())
                    .flatten()
            })
            .expect("Content-Length header");
        let start = header_end + 4;
        let end = start + len;
        assert!(end <= rest.len(), "body within output");
        messages.push(serde_json::from_slice(&rest[start..end]).expect("valid JSON body"));
        rest = &rest[end..];
    }
    messages
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// The `initialize` request (id 1).
pub fn initialize() -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"processId": null, "rootUri": "file:///w", "capabilities": {}},
    })
}

/// The `initialized` notification.
pub fn initialized() -> Value {
    json!({"jsonrpc": "2.0", "method": "initialized", "params": {}})
}

/// `shutdown` (id 2) followed by `exit`.
pub fn shutdown_exit() -> Vec<Value> {
    vec![
        json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}),
        json!({"jsonrpc": "2.0", "method": "exit"}),
    ]
}

/// Standard session prefix: initialize + initialized.
pub fn opening() -> Vec<Value> {
    vec![initialize(), initialized()]
}

/// A `textDocument/didOpen` notification.
pub fn did_open(uri: &str, language_id: &str, text: &str, version: i64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {"textDocument": {
            "uri": uri, "languageId": language_id, "version": version, "text": text,
        }},
    })
}

/// A full-sync `textDocument/didChange` notification.
pub fn did_change_full(uri: &str, text: &str, version: i64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didChange",
        "params": {
            "textDocument": {"uri": uri, "version": version},
            "contentChanges": [{"text": text}],
        },
    })
}

/// An incremental `textDocument/didChange` replacing one range.
pub fn did_change_range(
    uri: &str,
    start_line: u32,
    start_char: u32,
    end_line: u32,
    end_char: u32,
    text: &str,
    version: i64,
) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didChange",
        "params": {
            "textDocument": {"uri": uri, "version": version},
            "contentChanges": [{
                "range": {
                    "start": {"line": start_line, "character": start_char},
                    "end": {"line": end_line, "character": end_char},
                },
                "text": text,
            }],
        },
    })
}

/// A `textDocument/didClose` notification.
pub fn did_close(uri: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didClose",
        "params": {"textDocument": {"uri": uri}},
    })
}

/// Result field of the response carrying `id`, if present.
pub fn result_for(messages: &[Value], id: i64) -> Option<&Value> {
    messages
        .iter()
        .find(|m| m.get("id").and_then(Value::as_i64) == Some(id))
        .and_then(|m| m.get("result"))
}

/// Error code of the response carrying `id`, if present.
pub fn error_code_for(messages: &[Value], id: i64) -> Option<i64> {
    messages
        .iter()
        .find(|m| m.get("id").and_then(Value::as_i64) == Some(id))
        .and_then(|m| m.get("error"))
        .and_then(|e| e.get("code"))
        .and_then(Value::as_i64)
}

/// Params of every `publishDiagnostics` notification, in order.
pub fn publishes(messages: &[Value]) -> Vec<&Value> {
    messages
        .iter()
        .filter(|m| {
            m.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")
        })
        .map(|m| &m["params"])
        .collect()
}

/// Diagnostics array of the last publish for `uri` (empty when
/// the server never published for it).
pub fn last_diagnostics(messages: &[Value], uri: &str) -> Vec<Value> {
    publishes(messages)
        .into_iter()
        .rev()
        .find(|params| params.get("uri").and_then(Value::as_str) == Some(uri))
        .map_or_else(Vec::new, |params| {
            params["diagnostics"]
                .as_array()
                .expect("diagnostics array")
                .clone()
        })
}

/// `(start, end)` of a diagnostic as `(line, character)` pairs.
pub fn range_of(diagnostic: &Value) -> ((i64, i64), (i64, i64)) {
    let range = &diagnostic["range"];
    let pair = |pos: &Value| {
        (
            pos["line"].as_i64().expect("line"),
            pos["character"].as_i64().expect("character"),
        )
    };
    (pair(&range["start"]), pair(&range["end"]))
}

/// A `textDocument/hover` or `textDocument/definition` request.
pub fn text_position_request(id: i64, method: &str, uri: &str, line: u32, character: u32) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character},
        },
    })
}

/// UTF-16 code-unit count of `text[..byte]`, computed with plain
/// string operations (independent of the code under test).
pub fn utf16_len(text: &str) -> i64 {
    i64::try_from(text.encode_utf16().count()).expect("small")
}

/// LSP `(line, character-in-UTF-16-units)` of byte `offset` in
/// `src`, computed with plain string operations.
pub fn position_at(src: &str, offset: usize) -> (i64, i64) {
    let line = src[..offset].matches('\n').count();
    let line_start = src[..offset].rfind('\n').map_or(0, |at| at + 1);
    (
        i64::try_from(line).expect("small line"),
        utf16_len(&src[line_start..offset]),
    )
}

/// `(start, end)` of the `nth` occurrence of `needle` in `src`,
/// in UTF-16 `(line, character)` pairs via [`position_at`].
pub fn token_range(src: &str, needle: &str, nth: usize) -> ((i64, i64), (i64, i64)) {
    let at = src
        .match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("needle occurrence exists");
    (position_at(src, at), position_at(src, at + needle.len()))
}

/// `(start, end)` of a symbol's `range`/`selectionRange` field
/// as `(line, character)` pairs.
pub fn symbol_range_pair(symbol: &Value, field: &str) -> ((i64, i64), (i64, i64)) {
    let range = &symbol[field];
    let pair = |pos: &Value| {
        (
            pos["line"].as_i64().expect("line"),
            pos["character"].as_i64().expect("character"),
        )
    };
    (pair(&range["start"]), pair(&range["end"]))
}

/// `(name, kind)` tree skeleton of document symbols as JSON,
/// for structural asserts.
pub fn symbol_skeleton(symbols: &[Value]) -> Value {
    Value::Array(
        symbols
            .iter()
            .map(|symbol| {
                let mut node = json!({
                    "name": symbol["name"],
                    "kind": symbol["kind"],
                });
                if let Some(children) = symbol["children"].as_array() {
                    node["children"] = symbol_skeleton(children);
                }
                node
            })
            .collect(),
    )
}

/// One expected skeleton node (see [`symbol_skeleton`]).
pub fn symbol_node(name: &str, kind: i64, children: Vec<Value>) -> Value {
    let mut node = json!({"name": name, "kind": kind});
    if !children.is_empty() {
        node["children"] = Value::Array(children);
    }
    node
}

/// The `nth` sibling named by the last element of `path`,
/// descending `children` along the earlier elements.
pub fn find_symbol<'a>(symbols: &'a [Value], path: &[&str], nth: usize) -> &'a Value {
    if path.len() == 1 {
        return symbols
            .iter()
            .filter(|s| s["name"] == path[0])
            .nth(nth)
            .expect("symbol at path");
    }
    let parent = symbols
        .iter()
        .find(|s| s["name"] == path[0])
        .expect("parent symbol");
    find_symbol(
        parent["children"].as_array().expect("children"),
        &path[1..],
        nth,
    )
}

/// Hierarchical containment invariant: selection inside range,
/// and children inside their parent.
pub fn assert_symbol_contained(symbol: &Value) {
    let (start, end) = symbol_range_pair(symbol, "range");
    let (sel_start, sel_end) = symbol_range_pair(symbol, "selectionRange");
    assert!(
        start <= sel_start && sel_end <= end,
        "selection inside range: {symbol:?}"
    );
    if let Some(children) = symbol["children"].as_array() {
        for child in children {
            let (child_start, child_end) = symbol_range_pair(child, "range");
            assert!(
                start <= child_start && child_end <= end,
                "child inside parent: {child:?}"
            );
            assert_symbol_contained(child);
        }
    }
}

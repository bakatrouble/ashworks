//! `positionEncodings` negotiation and per-encoding position
//! conversion at the protocol level: the `initialize` matrix,
//! diagnostics ranges, formatting full-range edits, and
//! request-position decoding on non-ASCII lines.

use serde_json::{Value, json};

use crate::harness::{
    did_open, last_diagnostics, range_of, result_for, run_messages, shutdown_exit,
};

/// `initialize` (id 1) offering `encodings` in client order
/// (`None` omits `general.positionEncodings` entirely).
fn initialize_with_encodings(encodings: Option<&[&str]>) -> Value {
    let mut capabilities = json!({});
    if let Some(list) = encodings {
        capabilities["general"] = json!({"positionEncodings": list});
    }
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"processId": null, "rootUri": "file:///w", "capabilities": capabilities},
    })
}

/// Run a session negotiated with `encodings`, opening `docs`
/// then `extra`.
fn session(encodings: Option<&[&str]>, docs: &[(&str, &str, &str)], extra: &[Value]) -> Vec<Value> {
    let mut messages = vec![
        initialize_with_encodings(encodings),
        json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
    ];
    for &(uri, language_id, text) in docs {
        messages.push(did_open(uri, language_id, text, 1));
    }
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

fn negotiated(output: &[Value]) -> &Value {
    &result_for(output, 1).expect("initialize result")["capabilities"]["positionEncoding"]
}

/// `(line, column)` of byte `at` in `src` under UTF-32 (chars).
fn utf32_pos(src: &str, at: usize) -> (i64, i64) {
    let line = src[..at].matches('\n').count();
    let line_start = src[..at].rfind('\n').map_or(0, |index| index + 1);
    (
        i64::try_from(line).expect("small line"),
        i64::try_from(src[line_start..at].chars().count()).expect("small col"),
    )
}

/// `(line, column)` of byte `at` in `src` under UTF-8 (bytes).
fn utf8_pos(src: &str, at: usize) -> (i64, i64) {
    let line = src[..at].matches('\n').count();
    let line_start = src[..at].rfind('\n').map_or(0, |index| index + 1);
    (
        i64::try_from(line).expect("small line"),
        i64::try_from(at - line_start).expect("small col"),
    )
}

#[test]
fn negotiation_matrix_picks_first_supported_or_utf16() {
    let cases: Vec<(Option<&[&str]>, &str)> = vec![
        (Some(&["utf-8"]), "utf-8"),
        (Some(&["utf-8", "utf-16"]), "utf-8"),
        (Some(&["utf-32", "utf-16"]), "utf-32"),
        (Some(&["utf-16", "utf-8"]), "utf-16"),
        (Some(&["utf-7"]), "utf-16"),
        (Some(&["bogus", "utf-32"]), "utf-32"),
        (Some(&[]), "utf-16"),
        (None, "utf-16"),
    ];
    for (encodings, expected) in cases {
        let output = session(encodings, &[], &[]);
        assert_eq!(
            negotiated(&output),
            &json!(expected),
            "offered: {encodings:?}"
        );
    }
}

const BROKEN_AFTER_EMOJI: &str = concat!(
    "package p {\n",
    "    public class C {\n",
    "        public function m():void {\n",
    "            var s: String = \"\u{1F600}\"; var broken(:void {}\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn diagnostics_positions_follow_negotiated_encoding() {
    let uri = "file:///w/C.as";
    let docs = [(uri, "actionscript3", BROKEN_AFTER_EMOJI)];
    // The whole-file parser anchors this error at the `(` token.
    let anchor = BROKEN_AFTER_EMOJI.find("broken(").expect("broken") + "broken".len();
    for (encodings, expected) in [
        (Some(&["utf-8"][..]), utf8_pos(BROKEN_AFTER_EMOJI, anchor)),
        (Some(&["utf-32"][..]), utf32_pos(BROKEN_AFTER_EMOJI, anchor)),
    ] {
        let output = session(encodings, &docs, &[]);
        let diags = last_diagnostics(&output, uri);
        assert!(!diags.is_empty(), "parse errors publish: {diags:?}");
        let (start, _) = range_of(&diags[0]);
        assert_eq!(
            start, expected,
            "first error at the '(' after broken in {encodings:?}"
        );
        assert_eq!(start.0, 3, "the script line after the emoji");
    }
    // Default (no offer): UTF-16 columns (emoji counts double).
    let output = session(None, &docs, &[]);
    let diags = last_diagnostics(&output, uri);
    let line_start = BROKEN_AFTER_EMOJI[..anchor]
        .rfind('\n')
        .map_or(0, |index| index + 1);
    let prefix = &BROKEN_AFTER_EMOJI[line_start..anchor];
    let expected_utf16 = (
        3,
        i64::try_from(prefix.encode_utf16().count()).expect("small col"),
    );
    assert_eq!(range_of(&diags[0]).0, expected_utf16);
}

const SINGLE_LINE_EMOJI: &str =
    "package p { public class C { public function m():void { trace(\"\u{1F600}\"); } } }";

#[test]
fn formatting_edit_range_end_follows_negotiated_encoding() {
    let uri = "file:///w/C.as";
    for (encodings, expected_end) in [
        (
            Some(&["utf-8"][..]),
            utf8_pos(SINGLE_LINE_EMOJI, SINGLE_LINE_EMOJI.len()),
        ),
        (
            Some(&["utf-32"][..]),
            utf32_pos(SINGLE_LINE_EMOJI, SINGLE_LINE_EMOJI.len()),
        ),
    ] {
        let request = json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "textDocument/formatting",
            "params": {
                "textDocument": {"uri": uri},
                "options": {"tabSize": 4, "insertSpaces": true},
            },
        });
        let output = session(
            encodings,
            &[(uri, "actionscript3", SINGLE_LINE_EMOJI)],
            &[request],
        );
        let edits = result_for(&output, 10)
            .expect("formatting result")
            .as_array()
            .expect("edit array")
            .clone();
        assert_eq!(edits.len(), 1);
        assert_eq!(
            edits[0]["range"]["start"],
            json!({"line": 0, "character": 0})
        );
        assert_eq!(
            edits[0]["range"]["end"],
            json!({"line": expected_end.0, "character": expected_end.1}),
            "whole-document range end in {encodings:?}"
        );
        assert!(
            edits[0]["newText"]
                .as_str()
                .expect("newText")
                .ends_with('\n'),
            "formatter output ends with a final newline (default)"
        );
    }
}

const DEFINITION_SRC: &str = concat!(
    "package p {\n",
    "    public class C {\n",
    "        public var count: int = 0;\n",
    "        public function m():void {\n",
    "            var s: String = \"\u{1F600}\"; trace(count);\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn request_positions_decode_in_negotiated_utf32() {
    let uri = "file:///w/C.as";
    // The second `count` occurrence in the source is the use.
    let use_at = DEFINITION_SRC
        .match_indices("count")
        .nth(1)
        .map(|(at, _)| at)
        .expect("use occurrence");
    let (line, character) = utf32_pos(DEFINITION_SRC, use_at);
    let request = json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "textDocument/definition",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character},
        },
    });
    let output = session(
        Some(&["utf-32"]),
        &[(uri, "actionscript3", DEFINITION_SRC)],
        &[request],
    );
    let location = result_for(&output, 10).expect("definition result");
    assert_eq!(location["uri"], uri);
    let decl_at = DEFINITION_SRC.find("count").expect("decl occurrence");
    assert_eq!(
        range_of(location),
        {
            let start = utf32_pos(DEFINITION_SRC, decl_at);
            (start, utf32_pos(DEFINITION_SRC, decl_at + "count".len()))
        },
        "definition range encoded in UTF-32 chars on the declaration line"
    );
}

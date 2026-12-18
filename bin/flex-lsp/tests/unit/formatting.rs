//! Whole-document formatting: single full-range edit from the
//! shared `asformat-cli` formatter, options mapping,
//! idempotence, and the `null` cases (unparseable, MXML,
//! malformed). Expected texts are hand-written from the
//! formatter's documented rules, not recomputed via the crate.

use serde_json::{Value, json};

use crate::harness::{did_open, opening, position_at, result_for, run_messages, shutdown_exit};

const URI: &str = "file:///w/C.as";

const MESSY: &str = concat!(
    "package demo {\n",
    "public class C {\n",
    "public function m():void {\n",
    "var    x:int=1;\n",
    "if(x>0){trace( x );}\n",
    "}\n",
    "}\n",
    "}\n",
);

/// Default options: tab indentation, final newline.
const EXPECTED_TABS: &str = concat!(
    "package demo {\n",
    "\tpublic class C {\n",
    "\t\tpublic function m(): void {\n",
    "\t\t\tvar x: int = 1;\n",
    "\t\t\tif (x > 0) { trace(x); }\n",
    "\t\t}\n",
    "\t}\n",
    "}\n",
);

/// `insertSpaces` with `tabSize: 2`.
const EXPECTED_SPACES2: &str = concat!(
    "package demo {\n",
    "  public class C {\n",
    "    public function m(): void {\n",
    "      var x: int = 1;\n",
    "      if (x > 0) { trace(x); }\n",
    "    }\n",
    "  }\n",
    "}\n",
);

/// `insertSpaces` with `tabSize: 0` (formatter clamps to 1).
const EXPECTED_SPACES1: &str = concat!(
    "package demo {\n",
    " public class C {\n",
    "  public function m(): void {\n",
    "   var x: int = 1;\n",
    "   if (x > 0) { trace(x); }\n",
    "  }\n",
    " }\n",
    "}\n",
);

fn formatting_request(id: i64, uri: &str, options: Option<Value>) -> Value {
    let mut params = json!({"textDocument": {"uri": uri}});
    if let Some(options) = options {
        params["options"] = options;
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/formatting",
        "params": params,
    })
}

/// Open `docs` ((uri, languageId, text) triples), then run `extra`.
fn session(docs: &[(&str, &str, &str)], extra: &[Value]) -> Vec<Value> {
    let mut messages = opening();
    for &(uri, language_id, text) in docs {
        messages.push(did_open(uri, language_id, text, 1));
    }
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

fn edits(output: &[Value], id: i64) -> Vec<Value> {
    result_for(output, id)
        .expect("formatting result")
        .as_array()
        .expect("edit array")
        .clone()
}

/// Byte offset of an LSP `(line, character)` position in `text`
/// (0-based, UTF-16 units), computed independently here.
fn offset_of(text: &str, position: &Value) -> usize {
    let line = usize::try_from(position["line"].as_u64().expect("line")).expect("line fits");
    let character = position["character"].as_u64().expect("character");
    let mut offset = 0usize;
    for (index, slice) in text.split('\n').enumerate() {
        if index == line {
            let mut units = 0u64;
            for (at, ch) in slice.char_indices() {
                if units == character {
                    return offset + at;
                }
                units += u64::try_from(ch.len_utf16()).expect("utf16 len fits");
            }
            return offset + slice.len();
        }
        offset += slice.len() + 1;
    }
    text.len()
}

/// Apply one edit to `text` the way a client would.
fn apply_edit(text: &str, edit: &Value) -> String {
    let start = offset_of(text, &edit["range"]["start"]);
    let end = offset_of(text, &edit["range"]["end"]);
    let mut applied = String::with_capacity(text.len());
    applied.push_str(&text[..start]);
    applied.push_str(edit["newText"].as_str().expect("newText"));
    applied.push_str(&text[end..]);
    applied
}

#[test]
fn formatting_returns_single_full_range_edit() {
    let output = session(
        &[(URI, "actionscript3", MESSY)],
        &[formatting_request(10, URI, None)],
    );
    let result = edits(&output, 10);
    assert_eq!(
        result.len(),
        1,
        "exactly one whole-document edit: {result:?}"
    );
    let (end_line, end_character) = position_at(MESSY, MESSY.len());
    assert_eq!(
        result[0]["range"],
        json!({
            "start": {"line": 0, "character": 0},
            "end": {"line": end_line, "character": end_character},
        }),
        "the edit covers the whole document"
    );
    assert_eq!(result[0]["newText"], EXPECTED_TABS);
    assert_eq!(apply_edit(MESSY, &result[0]), EXPECTED_TABS);
}

#[test]
fn formatting_is_idempotent_on_formatted_text() {
    let output = session(
        &[(URI, "actionscript3", EXPECTED_TABS)],
        &[formatting_request(10, URI, None)],
    );
    let result = edits(&output, 10);
    assert_eq!(
        result.len(),
        1,
        "still one edit (a no-op replacement): {result:?}"
    );
    assert_eq!(result[0]["newText"], EXPECTED_TABS);
    assert_eq!(apply_edit(EXPECTED_TABS, &result[0]), EXPECTED_TABS);
}

#[test]
fn formatting_options_map_tab_size_and_insert_spaces() {
    let output = session(
        &[(URI, "actionscript3", MESSY)],
        &[
            formatting_request(10, URI, Some(json!({"tabSize": 2, "insertSpaces": true}))),
            formatting_request(11, URI, Some(json!({"tabSize": 0, "insertSpaces": true}))),
            formatting_request(12, URI, Some(json!({"insertFinalNewline": false}))),
        ],
    );
    assert_eq!(edits(&output, 10)[0]["newText"], EXPECTED_SPACES2);
    assert_eq!(
        edits(&output, 11)[0]["newText"],
        EXPECTED_SPACES1,
        "tabSize 0 passes through; the formatter clamps it to 1"
    );
    let no_final = edits(&output, 12)[0]["newText"]
        .as_str()
        .expect("newText")
        .to_string();
    assert_eq!(no_final, EXPECTED_TABS.trim_end_matches('\n'));
    assert!(!no_final.ends_with('\n'));
}

#[test]
fn unparseable_mxml_malformed_and_range_formatting_answer_null() {
    let broken_uri = "file:///w/Broken.as";
    let mxml_uri = "file:///w/View.mxml";
    let output = session(
        &[
            (
                broken_uri,
                "actionscript3",
                "package p { public class C { public function m( { } } }\n",
            ),
            (
                mxml_uri,
                "mxml",
                "<mx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" />\n",
            ),
        ],
        &[
            formatting_request(10, broken_uri, None),
            formatting_request(11, mxml_uri, None),
            formatting_request(12, "file:///w/Never.as", None),
            json!({
                "jsonrpc": "2.0", "id": 13, "method": "textDocument/formatting",
                "params": {},
            }),
            json!({
                "jsonrpc": "2.0", "id": 14, "method": "textDocument/rangeFormatting",
                "params": {
                    "textDocument": {"uri": broken_uri},
                    "range": {
                        "start": {"line": 0, "character": 0},
                        "end": {"line": 0, "character": 0},
                    },
                    "options": {"tabSize": 4, "insertSpaces": true},
                },
            }),
        ],
    );
    for id in [10, 11, 12, 13, 14] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null (unparseable / MXML / unknown / malformed / range)"
        );
    }
}

fn range_formatting_request(
    id: i64,
    uri: &str,
    start_line: u32,
    start_char: u32,
    end_line: u32,
    end_char: u32,
) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/rangeFormatting",
        "params": {
            "textDocument": {"uri": uri},
            "range": {
                "start": {"line": start_line, "character": start_char},
                "end": {"line": end_line, "character": end_char},
            },
            "options": {"tabSize": 4, "insertSpaces": false},
        },
    })
}

#[test]
fn range_formatting_emits_only_differing_lines_inside_range() {
    // MESSY differs from EXPECTED_TABS on lines 1..=6; a range
    // covering exactly those lines (start of line 7 is its end)
    // formats the whole document by applying the one edit.
    let output = session(
        &[(URI, "actionscript3", MESSY)],
        &[range_formatting_request(10, URI, 1, 0, 7, 0)],
    );
    let edits = edits(&output, 10);
    assert_eq!(edits.len(), 1, "one lines edit: {edits:?}");
    assert_eq!(apply_edit(MESSY, &edits[0]), EXPECTED_TABS);
}

#[test]
fn range_formatting_outside_or_partial_range_answers_null() {
    let output = session(
        &[(URI, "actionscript3", MESSY)],
        &[
            // Only lines 3-4: differing lines 1-2 lie before it.
            range_formatting_request(10, URI, 3, 0, 4, 22),
            // Mid-line start on a differing line.
            range_formatting_request(11, URI, 1, 5, 7, 0),
            // End before the last differing line closes.
            range_formatting_request(12, URI, 1, 0, 6, 1),
        ],
    );
    for id in [10, 11, 12] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id}: formatter changes reach outside the range"
        );
    }
}

#[test]
fn range_formatting_already_formatted_answers_empty_array() {
    let output = session(
        &[(URI, "actionscript3", EXPECTED_TABS)],
        &[range_formatting_request(10, URI, 0, 0, 7, 1)],
    );
    assert_eq!(edits(&output, 10), Vec::<Value>::new());
}

#[test]
fn empty_document_answers_single_empty_edit() {
    let uri = "file:///w/Empty.as";
    let output = session(
        &[(uri, "actionscript3", "")],
        &[formatting_request(10, uri, None)],
    );
    assert_eq!(
        edits(&output, 10),
        vec![json!({
            "range": {
                "start": {"line": 0, "character": 0},
                "end": {"line": 0, "character": 0},
            },
            "newText": "",
        })]
    );
}

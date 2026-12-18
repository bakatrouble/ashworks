//! `textDocument/prepareRename` + `textDocument/rename`:
//! verified-occurrence edits (locals, cross-file members,
//! shadowing), and the `null` boundaries (external imports,
//! invalid new names, missing params).
//!
//! Occurrence ranges reuse the harness `token_range` notion:
//! expected edit ranges are computed from the fixture text
//! with plain string operations.

use serde_json::{Value, json};

use crate::harness::{
    did_open, opening, position_at, result_for, run_messages, shutdown_exit, token_range,
};

const MAIN_URI: &str = "file:///w/Main.as";
const UTIL_URI: &str = "file:///w/Util.as";

const UTIL_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Util {\n",
    "        public function run():void {}\n",
    "    }\n",
    "}\n",
);

const MAIN_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        public function m(u: Util):void {\n",
    "            var total: int = 0;\n",
    "            total = total + 1;\n",
    "            u.run();\n",
    "        }\n",
    "    }\n",
    "}\n",
);

/// Position (line, UTF-16 character) of the `nth` occurrence
/// of `needle` in `src`.
fn pos_of(src: &str, needle: &str, nth: usize) -> (u32, u32) {
    let at = src
        .match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("needle occurrence exists");
    let (line, character) = position_at(src, at);
    (
        u32::try_from(line).expect("small line"),
        u32::try_from(character).expect("small col"),
    )
}

fn rename_request(
    id: i64,
    method: &str,
    uri: &str,
    line: u32,
    character: u32,
    new_name: Option<&str>,
) -> Value {
    let mut params = json!({
        "textDocument": {"uri": uri},
        "position": {"line": line, "character": character},
    });
    if let Some(new_name) = new_name {
        params["newName"] = json!(new_name);
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    })
}

/// Open Main (and Util unless `with_util` is false), then `extra`.
fn session(with_util: bool, extra: &[Value]) -> Vec<Value> {
    let mut messages = opening();
    if with_util {
        messages.push(did_open(UTIL_URI, "actionscript3", UTIL_SRC, 1));
    }
    messages.push(did_open(MAIN_URI, "actionscript3", MAIN_SRC, 1));
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

/// Expected `range` JSON for the `nth` occurrence of `needle`.
fn expected_range(src: &str, needle: &str, nth: usize) -> Value {
    let ((sl, sc), (el, ec)) = token_range(src, needle, nth);
    json!({
        "start": {"line": sl, "character": sc},
        "end": {"line": el, "character": ec},
    })
}

#[test]
fn rename_local_from_use_edits_declaration_and_uses() {
    let (line, character) = pos_of(MAIN_SRC, "total", 2);
    let output = session(
        true,
        &[rename_request(
            10,
            "textDocument/rename",
            MAIN_URI,
            line,
            character,
            Some("sum"),
        )],
    );
    let result = result_for(&output, 10).expect("rename result");
    let edits = result["changes"][MAIN_URI].as_array().expect("edits");
    assert_eq!(edits.len(), 3, "declaration + two uses: {edits:?}");
    for (nth, edit) in edits.iter().enumerate() {
        assert_eq!(edit["newText"], json!("sum"));
        assert_eq!(edit["range"], expected_range(MAIN_SRC, "total", nth));
    }
    assert_eq!(result["changes"].as_object().expect("changes").len(), 1);
}

#[test]
fn rename_from_declaration_and_prepare_agree() {
    let (line, character) = pos_of(MAIN_SRC, "total", 0);
    let output = session(
        true,
        &[
            rename_request(
                10,
                "textDocument/prepareRename",
                MAIN_URI,
                line,
                character,
                None,
            ),
            rename_request(
                11,
                "textDocument/rename",
                MAIN_URI,
                line,
                character,
                Some("sum"),
            ),
        ],
    );
    let prepared = result_for(&output, 10).expect("prepare result");
    assert_eq!(prepared["placeholder"], json!("total"));
    assert_eq!(prepared["range"], expected_range(MAIN_SRC, "total", 0));
    let edits = result_for(&output, 11).expect("rename result")["changes"][MAIN_URI]
        .as_array()
        .expect("edits")
        .clone();
    assert_eq!(edits.len(), 3);
}

#[test]
fn rename_cross_file_member_edits_both_documents() {
    let (line, character) = pos_of(MAIN_SRC, "run", 0);
    let output = session(
        true,
        &[rename_request(
            10,
            "textDocument/rename",
            MAIN_URI,
            line,
            character,
            Some("execute"),
        )],
    );
    let changes = result_for(&output, 10).expect("rename result")["changes"]
        .as_object()
        .expect("changes")
        .clone();
    let main_edits = changes[MAIN_URI].as_array().expect("main edits");
    let util_edits = changes[UTIL_URI].as_array().expect("util edits");
    assert_eq!(main_edits.len(), 1, "the call site: {main_edits:?}");
    assert_eq!(util_edits.len(), 1, "the declaration: {util_edits:?}");
    assert_eq!(main_edits[0]["range"], expected_range(MAIN_SRC, "run", 0));
    assert_eq!(util_edits[0]["range"], expected_range(UTIL_SRC, "run", 0));
    assert_eq!(util_edits[0]["newText"], json!("execute"));
}

#[test]
fn rename_shadowed_local_leaves_member_alone() {
    let src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public var count: int = 0;\n",
        "        public function m():void {\n",
        "            var count: String;\n",
        "            trace(count);\n",
        "            trace(this.count);\n",
        "        }\n",
        "    }\n",
        "}\n",
    );
    let mut messages = opening();
    messages.push(did_open(MAIN_URI, "actionscript3", src, 1));
    let (line, character) = pos_of(src, "count", 2);
    messages.push(rename_request(
        10,
        "textDocument/rename",
        MAIN_URI,
        line,
        character,
        Some("label"),
    ));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    let edits = result_for(&output, 10).expect("rename result")["changes"][MAIN_URI]
        .as_array()
        .expect("edits")
        .clone();
    assert_eq!(
        edits.len(),
        2,
        "local declaration + its use only: {edits:?}"
    );
    assert_eq!(edits[0]["range"], expected_range(src, "count", 1));
    assert_eq!(edits[1]["range"], expected_range(src, "count", 2));
}

#[test]
fn rename_external_import_and_invalid_names_answer_null() {
    // No Util document open: `Util` seeds at the import binding.
    let (line, character) = pos_of(MAIN_SRC, "Util", 1);
    let output = session(
        false,
        &[
            rename_request(
                10,
                "textDocument/rename",
                MAIN_URI,
                line,
                character,
                Some("Widget"),
            ),
            rename_request(
                11,
                "textDocument/prepareRename",
                MAIN_URI,
                line,
                character,
                None,
            ),
        ],
    );
    for id in [10, 11] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id}: external import answers null"
        );
    }

    let (line, character) = pos_of(MAIN_SRC, "total", 1);
    let mut requests = Vec::new();
    for (offset, bad) in ["1abc", "class", "a b", "", "with-dash"]
        .into_iter()
        .enumerate()
    {
        requests.push(rename_request(
            20 + i64::try_from(offset).expect("small"),
            "textDocument/rename",
            MAIN_URI,
            line,
            character,
            Some(bad),
        ));
    }
    requests.push(rename_request(
        30,
        "textDocument/rename",
        MAIN_URI,
        line,
        character,
        None,
    ));
    let output = session(true, &requests);
    for id in [20, 21, 22, 23, 24, 30] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id}: invalid/missing newName answers null"
        );
    }
}

//! Document sync and `publishDiagnostics`: appear on
//! open/change, clear on fix/close, UTF-16 positions, and
//! deterministic ordering.

use serde_json::Value;

use crate::harness::{
    decode, did_change_full, did_change_range, did_close, did_open, last_diagnostics, opening,
    range_of, run_messages, run_raw, shutdown_exit, utf16_len,
};

const VALID_AS: &str = "package {\npublic class T {\npublic function f():void { var s:String = \"hi\"; trace(s); }\n}\n}\n";
const STRAY_AS: &str = "package { }\n@@@";
const DUP_AS: &str = "package {\npublic class Dup100 {\npublic function m():void {}\npublic function m():void {}\n}\n}\n";
const EMOJI_AT_AS: &str = "package {\npublic class T {\npublic function f():void { var s:String = \"\u{1F600}\u{4E2D}\"; @ }\n}\n}\n";
const EMOJI_VALID_AS: &str = "package {\npublic class T {\npublic function f():void { var s:String = \"\u{1F600}\u{4E2D}\"; }\n}\n}\n";
const MISMATCHED_MXML: &str = "<s:A xmlns:s=\"library://ns.adobe.com/flex/spark\"><s:B/></s:C>";
const VALID_MXML: &str = "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"><s:Button id=\"b\"/></s:Application>";

fn session(extra: Vec<Value>) -> Vec<Value> {
    let mut messages = opening();
    messages.extend(extra);
    messages.extend(shutdown_exit());
    messages
}

#[test]
fn as_parse_error_appears_on_open_and_clears_on_full_fix() {
    let uri = "file:///w/Stray.as";
    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", STRAY_AS, 1));
    messages.push(did_change_full(uri, VALID_AS, 2));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);

    assert!(
        last_diagnostics(&output, uri).is_empty(),
        "fix clears diagnostics"
    );

    // The open-state publish alone: broken text, one diagnostic.
    let mut prefix = opening();
    prefix.push(did_open(uri, "actionscript3", STRAY_AS, 1));
    let (_, prefix_output) = run_messages(&prefix);
    let diags = last_diagnostics(&prefix_output, uri);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(diags[0]["severity"], 1);
    assert_eq!(range_of(&diags[0]), ((1, 1), (1, 2)));
    assert!(
        diags[0]["message"]
            .as_str()
            .expect("message")
            .contains("expecting identifier"),
        "got: {}",
        diags[0]["message"]
    );
}

#[test]
fn as_semantic_check_reports_duplicate_definition() {
    let uri = "file:///w/Dup100.as";
    let messages = session(vec![did_open(uri, "actionscript3", DUP_AS, 1)]);
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    let diags = last_diagnostics(&output, uri);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(diags[0]["severity"], 1);
    assert_eq!(diags[0]["message"], "Duplicate function definition.");
    // CheckDiagnostic (line 4, col 17) 1-based -> LSP (3, 16).
    assert_eq!(range_of(&diags[0]), ((3, 16), (3, 17)));
}

#[test]
fn as_diagnostic_position_is_utf16_after_emoji_and_cjk() {
    let uri = "file:///w/Emoji.as";
    let messages = session(vec![did_open(uri, "actionscript3", EMOJI_AT_AS, 1)]);
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    let diags = last_diagnostics(&output, uri);
    assert!(!diags.is_empty(), "got: {diags:?}");

    // The error anchors at the `}` after `@` on line 3. Its
    // UTF-16 column counts the emoji as 2 units (a char column
    // would say 50; UTF-16 says 51).
    let line = EMOJI_AT_AS.lines().nth(2).expect("line 3");
    let brace = line.find('}').expect("closing brace");
    let expected = utf16_len(&line[..brace]);
    assert_eq!(expected, 51, "fixture sanity: emoji counts twice");
    let (start, end) = range_of(&diags[0]);
    assert_eq!(start, (2, expected), "got: {:?}", diags[0]);
    assert_eq!(end, (2, expected + 1));
}

#[test]
fn incremental_edit_after_emoji_breaks_then_fixes() {
    let uri = "file:///w/Emoji.as";
    let line = EMOJI_VALID_AS.lines().nth(2).expect("line 3");
    let brace = line.find('}').expect("closing brace");
    let insert_at = u32::try_from(utf16_len(&line[..brace])).expect("fits u32");

    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", EMOJI_VALID_AS, 1));
    // Insert "@ " right before the closing brace, addressed in
    // UTF-16 units (the emoji before it counts as 2).
    messages.push(did_change_range(uri, 2, insert_at, 2, insert_at, "@ ", 2));
    let mut broken = messages.clone();
    broken.extend(shutdown_exit());
    let (_, broken_output) = run_messages(&broken);
    let diags = last_diagnostics(&broken_output, uri);
    assert!(
        !diags.is_empty(),
        "inserted @ must diagnose: {broken_output:?}"
    );
    assert_eq!(range_of(&diags[0]).0, (2, i64::from(insert_at) + 2));

    messages.push(did_change_range(uri, 2, insert_at, 2, insert_at + 2, "", 3));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert!(
        last_diagnostics(&output, uri).is_empty(),
        "removing the edit clears diagnostics"
    );
}

#[test]
fn did_close_publishes_empty_diagnostics() {
    let uri = "file:///w/Stray.as";
    let messages = session(vec![
        did_open(uri, "actionscript3", STRAY_AS, 1),
        did_close(uri),
    ]);
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert!(last_diagnostics(&output, uri).is_empty(), "close clears");
    let publishes: Vec<&Value> = output
        .iter()
        .filter(|m| {
            m.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")
        })
        .collect();
    assert_eq!(
        publishes.len(),
        2,
        "open publishes, close clears: {publishes:?}"
    );
    assert_eq!(publishes[1]["params"]["diagnostics"], serde_json::json!([]));
}

#[test]
fn mxml_parse_error_appears_and_clears_on_fix() {
    let uri = "file:///w/App.mxml";
    let mut prefix = opening();
    prefix.push(did_open(uri, "mxml", MISMATCHED_MXML, 1));
    let (_, prefix_output) = run_messages(&prefix);
    let diags = last_diagnostics(&prefix_output, uri);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(diags[0]["severity"], 1);
    assert_eq!(
        diags[0]["message"],
        "The element type 's:A' must be terminated by the matching end-tag '</s:A>'."
    );
    // MismatchedEnd (line 1, col 58) 1-based -> LSP (0, 57).
    assert_eq!(range_of(&diags[0]).0, (0, 57));

    let messages = session(vec![
        did_open(uri, "mxml", MISMATCHED_MXML, 1),
        did_change_full(uri, VALID_MXML, 2),
    ]);
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert!(last_diagnostics(&output, uri).is_empty());
}

#[test]
fn unsupported_extension_publishes_no_diagnostics() {
    let uri = "file:///w/notes.txt";
    let messages = session(vec![did_open(uri, "plaintext", "@@@ not code", 1)]);
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert!(last_diagnostics(&output, uri).is_empty());
}

#[test]
fn sibling_open_and_close_republish_affected_diagnostics() {
    // Main calls `u.run(1)`; with Util closed the arity is
    // unknowable (open-world silent). Opening Util must
    // republish Main with the arity error — Main itself is
    // never edited — and closing Util must clear it again.
    let main_uri = "file:///w/Main.as";
    let util_uri = "file:///w/Util.as";
    let main_src = concat!(
        "package helpers {\n",
        "    import helpers.Util;\n",
        "    public class Main {\n",
        "        public function m(u: Util):void { u.run(1); }\n",
        "    }\n",
        "}\n",
    );
    let util_src = concat!(
        "package helpers {\n",
        "    public class Util {\n",
        "        public function run():void {}\n",
        "    }\n",
        "}\n",
    );

    let mut prefix = opening();
    prefix.push(did_open(main_uri, "actionscript3", main_src, 1));
    let (_, prefix_output) = run_messages(&prefix);
    assert!(
        last_diagnostics(&prefix_output, main_uri).is_empty(),
        "arity unknowable while Util is closed"
    );

    let mut messages = opening();
    messages.push(did_open(main_uri, "actionscript3", main_src, 1));
    messages.push(did_open(util_uri, "actionscript3", util_src, 1));
    let (_, opened_output) = run_messages(&messages);
    let diags = last_diagnostics(&opened_output, main_uri);
    assert_eq!(diags.len(), 1, "sibling open republishes Main: {diags:?}");
    assert!(
        diags[0]["message"]
            .as_str()
            .expect("message")
            .contains("Incorrect number of arguments"),
        "got: {}",
        diags[0]["message"]
    );

    messages.push(did_close(util_uri));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert!(
        last_diagnostics(&output, main_uri).is_empty(),
        "sibling close clears Main again"
    );
}

#[test]
fn diagnostics_output_is_byte_identical_across_runs() {
    let uri = "file:///w/Multi.as";
    // Parser-recovery cascade (see asc-frontend recovery tests):
    // a semicolon/identifier pair on line 3, then missing-`}` at EOF.
    let text =
        "package {\npublic class P4 {\n    private var count:int {= 0; var y:int = 1;\n}\n}\n";
    let messages = session(vec![did_open(uri, "actionscript3", text, 1)]);
    let input: String = messages.iter().map(crate::harness::frame_value).collect();
    let (code_a, bytes_a) = run_raw(&input);
    let (code_b, bytes_b) = run_raw(&input);
    assert_eq!(code_a, 0);
    assert_eq!(code_b, 0);
    assert_eq!(bytes_a, bytes_b, "identical sessions, identical bytes");

    let output = decode(&bytes_a);
    let diags = last_diagnostics(&output, uri);
    assert!(diags.len() >= 2, "multiple errors recovered: {diags:?}");
    let starts: Vec<(i64, i64)> = diags.iter().map(|d| range_of(d).0).collect();
    let mut sorted = starts.clone();
    sorted.sort_unstable();
    assert_eq!(starts, sorted, "diagnostics published in position order");
}

#[test]
fn as2_document_with_legacy_operator_is_clean() {
    // `eq` is AS2-only surface (AS3 parse would reject it as two
    // adjacent identifiers); the marker routes the document to
    // the flex-as2 frontend, which parses it cleanly.
    let uri = "file:///w/Legacy.as";
    let text = "onClipEvent(enterFrame) { var ok = (1 eq 1); }\n";
    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", text, 1));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert!(
        last_diagnostics(&output, uri).is_empty(),
        "AS2 document must publish no diagnostics: {:?}",
        last_diagnostics(&output, uri)
    );
}

#[test]
fn as2_document_syntax_error_carries_flex_as2_code() {
    let uri = "file:///w/Broken.as";
    let text = "onClipEvent(enterFrame) { var x = ; }\n";
    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", text, 1));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    let diags = last_diagnostics(&output, uri);
    assert!(!diags.is_empty(), "expected AS2 parse diagnostics");
    assert!(
        diags.iter().any(|d| d["code"] == "flex-as2.parse"),
        "expected flex-as2.parse diagnostic code: {diags:?}"
    );
}

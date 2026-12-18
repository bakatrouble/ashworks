//! SWC-backed symbols (`initializationOptions.swcPaths`):
//! member completion and hover for `com.rsl.Widget`, which
//! exists only in the in-tree `libRsl.swc` fixture
//! (`tests/coverage/cases/modes/lib-external-library-path/`,
//! instance traits `area(): int` and `w: int`, no statics, no
//! source location — definition stays at the import).

use serde_json::{Value, json};

use crate::harness::{
    did_open, initialized, position_at, result_for, run_messages, shutdown_exit,
    text_position_request, token_range,
};

const MAIN_URI: &str = "file:///w/Main.as";

/// Absolute path of the committed SWC fixture.
fn swc_fixture() -> String {
    format!(
        "{}/../../tests/coverage/cases/modes/lib-external-library-path/libRsl.swc",
        crate::manifest_dir().display()
    )
}

/// `initialize` carrying the given `swcPaths` (id 1).
fn initialize_with_swcs(paths: &[String]) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "processId": null,
            "rootUri": "file:///w",
            "capabilities": {},
            "initializationOptions": {"swcPaths": paths},
        },
    })
}

/// Position (line, UTF-16 character) just after the `nth`
/// occurrence of `needle` in `src`.
fn pos_after(src: &str, needle: &str, nth: usize) -> (u32, u32) {
    let at = src
        .match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("needle occurrence exists");
    let (line, character) = position_at(src, at + needle.len());
    (
        u32::try_from(line).expect("small line"),
        u32::try_from(character).expect("small col"),
    )
}

/// Position of the start of the `nth` occurrence of `needle`.
fn pos_start(src: &str, needle: &str, nth: usize) -> (u32, u32) {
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

fn completion_at(id: i64, uri: &str, src: &str, needle: &str, nth: usize) -> Value {
    let (line, character) = pos_after(src, needle, nth);
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/completion",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character},
        },
    })
}

/// Session over one Main document with `paths` as `swcPaths`.
fn session(main_text: &str, paths: &[String], extra: &[Value]) -> Vec<Value> {
    let mut messages = vec![initialize_with_swcs(paths), initialized()];
    messages.push(did_open(MAIN_URI, "actionscript3", main_text, 1));
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

const MEMBER_SRC: &str = concat!(
    "package helpers {\n",
    "    import com.rsl.Widget;\n",
    "    public class Main {\n",
    "        public function m():void {\n",
    "            var w: Widget;\n",
    "            w.\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn typed_receiver_lists_swc_members() {
    let output = session(
        MEMBER_SRC,
        &[swc_fixture()],
        &[completion_at(10, MAIN_URI, MEMBER_SRC, "w.", 0)],
    );
    let items = result_for(&output, 10)
        .expect("completion result")
        .as_array()
        .expect("item array")
        .clone();
    let labels_kinds: Vec<Value> = items
        .iter()
        .map(|item| json!([item["label"], item["kind"], item["detail"]]))
        .collect();
    assert_eq!(
        Value::Array(labels_kinds),
        json!([
            ["area", 2, "public function area(): int"],
            ["w", 5, "public var w: int"],
        ])
    );
}

#[test]
fn class_name_receiver_lists_swc_statics_empty() {
    let src = concat!(
        "package helpers {\n",
        "    import com.rsl.Widget;\n",
        "    public class Main {\n",
        "        public function m():void {\n",
        "            var w: Widget;\n",
        "            Widget.\n",
        "        }\n",
        "    }\n",
        "}\n",
    );
    let output = session(
        src,
        &[swc_fixture()],
        &[completion_at(10, MAIN_URI, src, "Widget.", 0)],
    );
    assert_eq!(
        result_for(&output, 10).expect("completion result"),
        &json!([]),
        "the SWC type resolves (statics: none) — [] not null"
    );
}

const COMPLETE_SRC: &str = concat!(
    "package helpers {\n",
    "    import com.rsl.Widget;\n",
    "    public class Main {\n",
    "        public function m():void {\n",
    "            var w: Widget;\n",
    "            var n: int = w.area();\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn hover_type_and_member_come_from_swc_tables() {
    let (type_line, type_char) = pos_start(COMPLETE_SRC, "Widget", 1);
    let (member_line, member_char) = pos_start(COMPLETE_SRC, "area", 0);
    let output = session(
        COMPLETE_SRC,
        &[swc_fixture()],
        &[
            text_position_request(10, "textDocument/hover", MAIN_URI, type_line, type_char),
            text_position_request(11, "textDocument/hover", MAIN_URI, member_line, member_char),
        ],
    );
    assert_eq!(
        result_for(&output, 10).expect("hover result")["contents"]["value"],
        json!("```actionscript\nclass com.rsl.Widget\n```")
    );
    assert_eq!(
        result_for(&output, 11).expect("hover result")["contents"]["value"],
        json!("```actionscript\npublic function area(): int\n```")
    );
}

#[test]
fn definition_stays_at_import_without_source_location() {
    let (line, character) = pos_start(COMPLETE_SRC, "Widget", 1);
    let output = session(
        COMPLETE_SRC,
        &[swc_fixture()],
        &[text_position_request(
            10,
            "textDocument/definition",
            MAIN_URI,
            line,
            character,
        )],
    );
    let location = result_for(&output, 10).expect("definition result");
    assert_eq!(location["uri"], json!(MAIN_URI));
    // The resolver's import-binding span is the path's head
    // segment; that is where definition has always landed for
    // unresolved imports, SWC or not.
    let ((sl, sc), (el, ec)) = token_range(COMPLETE_SRC, "com", 0);
    assert_eq!(
        location["range"],
        json!({
            "start": {"line": sl, "character": sc},
            "end": {"line": el, "character": ec},
        }),
        "SWC catalogs carry no source location: jump to the import"
    );
}

#[test]
fn without_swc_config_behaviour_is_unchanged() {
    let (line, character) = pos_start(COMPLETE_SRC, "Widget", 1);
    let output = session(
        COMPLETE_SRC,
        &[],
        &[text_position_request(
            10,
            "textDocument/hover",
            MAIN_URI,
            line,
            character,
        )],
    );
    assert_eq!(
        result_for(&output, 10).expect("hover result")["contents"]["value"],
        json!("```actionscript\nimport com.rsl.Widget\n```"),
        "no SWC configured: the import-binding fallback stands"
    );

    let output = session(
        MEMBER_SRC,
        &[],
        &[completion_at(10, MAIN_URI, MEMBER_SRC, "w.", 0)],
    );
    assert!(
        result_for(&output, 10).expect("result present").is_null(),
        "no SWC configured: external receiver answers null"
    );
}

#[test]
fn unreadable_swc_path_is_skipped_not_fatal() {
    let output = session(
        MEMBER_SRC,
        &["/nonexistent/definitely-not-here.swc".to_string()],
        &[completion_at(10, MAIN_URI, MEMBER_SRC, "w.", 0)],
    );
    assert!(
        result_for(&output, 10).expect("result present").is_null(),
        "a bad swcPaths entry degrades to the no-SWC behaviour"
    );
}

#[test]
fn type_position_offers_imported_swc_type() {
    let src = concat!(
        "package helpers {\n",
        "    import com.rsl.Widget;\n",
        "    public class Main {\n",
        "        public function m():void {\n",
        "            var x: Wid\n",
        "        }\n",
        "    }\n",
        "}\n",
    );
    let output = session(
        src,
        &[swc_fixture()],
        &[completion_at(10, MAIN_URI, src, "var x: Wid", 0)],
    );
    let items = result_for(&output, 10)
        .expect("completion result")
        .as_array()
        .expect("item array")
        .clone();
    let widget = items
        .iter()
        .find(|item| item["label"] == "Widget")
        .expect("Widget offered at the type position");
    assert_eq!(widget["detail"], json!("import com.rsl.Widget"));
}

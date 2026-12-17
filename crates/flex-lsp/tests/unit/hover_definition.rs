//! Hover and go-to-definition over open ActionScript documents:
//! real signatures at declaration and use sites, same-file and
//! cross-file definition targets, null for unknown positions, and
//! UTF-16 cursor handling with non-ASCII content.

use serde_json::{Value, json};

use crate::harness::{
    did_open, opening, range_of, result_for, run_messages, shutdown_exit, text_position_request,
    utf16_len,
};

const MAIN_URI: &str = "file:///w/Main.as";
const UTIL_URI: &str = "file:///w/Util.as";

const MAIN_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "\n",
    "    public class Main {\n",
    "        private var count: int = 0;\n",
    "\n",
    "        public function greet(name: String): String {\n",
    "            var upper: String = name;\n",
    "            trace(count);\n",
    "            trace(upper);\n",
    "            greet(name);\n",
    "            trace(missing);\n",
    "            var u: Util = new Util();\n",
    "            u.run();\n",
    "            return upper;\n",
    "        }\n",
    "    }\n",
    "}\n",
);

const UTIL_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Util {\n",
    "        public function run():void {}\n",
    "    }\n",
    "}\n",
);

/// LSP `(line, character-in-UTF-16-units)` of byte `offset` in
/// `src`, computed with plain string operations.
fn position_at(src: &str, offset: usize) -> (u32, u32) {
    let line = src[..offset].matches('\n').count();
    let line_start = src[..offset].rfind('\n').map_or(0, |at| at + 1);
    let character = utf16_len(&src[line_start..offset]);
    (
        u32::try_from(line).expect("small line"),
        u32::try_from(character).expect("small col"),
    )
}

/// Position of the `nth` occurrence of `needle` in `src`.
fn pos_of(src: &str, needle: &str, nth: usize) -> (u32, u32) {
    let at = src
        .match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("needle occurrence exists");
    position_at(src, at)
}

/// Standard session: open both documents, then run `extra`.
fn session(extra: &[Value]) -> Vec<Value> {
    let mut messages = opening();
    messages.push(did_open(UTIL_URI, "actionscript3", UTIL_SRC, 1));
    messages.push(did_open(MAIN_URI, "actionscript3", MAIN_SRC, 1));
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

fn req(id: i64, method: &str, uri: &str, src: &str, needle: &str, nth: usize) -> Value {
    let (line, character) = pos_of(src, needle, nth);
    text_position_request(id, method, uri, line, character)
}

fn hover_text(result: &Value) -> &str {
    result["contents"]["value"]
        .as_str()
        .expect("markdown contents")
}

#[test]
fn hover_on_function_declaration_returns_signature() {
    let output = session(&[req(
        10,
        "textDocument/hover",
        MAIN_URI,
        MAIN_SRC,
        "greet",
        0,
    )]);
    let hover = result_for(&output, 10).expect("hover result");
    assert!(
        hover_text(hover).contains("function greet(name: String): String"),
        "got: {}",
        hover["contents"]["value"]
    );
    let expected_start = pos_of(MAIN_SRC, "greet", 0);
    let (start, _) = range_of(hover);
    assert_eq!(
        start,
        (i64::from(expected_start.0), i64::from(expected_start.1)),
        "hover range starts at the declaration name"
    );
}

#[test]
fn hover_on_function_call_returns_signature() {
    let output = session(&[req(
        10,
        "textDocument/hover",
        MAIN_URI,
        MAIN_SRC,
        "greet",
        1,
    )]);
    let hover = result_for(&output, 10).expect("hover result");
    assert!(
        hover_text(hover).contains("function greet(name: String): String"),
        "got: {}",
        hover["contents"]["value"]
    );
}

#[test]
fn hover_on_variable_use_returns_declaration() {
    let output = session(&[req(
        10,
        "textDocument/hover",
        MAIN_URI,
        MAIN_SRC,
        "count",
        1,
    )]);
    let hover = result_for(&output, 10).expect("hover result");
    assert!(
        hover_text(hover).contains("var count: int"),
        "got: {}",
        hover["contents"]["value"]
    );
}

#[test]
fn hover_on_parameter_use_returns_parameter() {
    let output = session(&[req(10, "textDocument/hover", MAIN_URI, MAIN_SRC, "name", 1)]);
    let hover = result_for(&output, 10).expect("hover result");
    assert!(
        hover_text(hover).contains("name: String"),
        "got: {}",
        hover["contents"]["value"]
    );
}

#[test]
fn hover_on_imported_class_use_returns_class() {
    let output = session(&[req(10, "textDocument/hover", MAIN_URI, MAIN_SRC, "Util", 2)]);
    let hover = result_for(&output, 10).expect("hover result");
    assert!(
        hover_text(hover).contains("class Util"),
        "got: {}",
        hover["contents"]["value"]
    );
}

#[test]
fn hover_on_cross_file_method_call_returns_signature() {
    let output = session(&[req(10, "textDocument/hover", MAIN_URI, MAIN_SRC, "run", 0)]);
    let hover = result_for(&output, 10).expect("hover result");
    assert!(
        hover_text(hover).contains("function run(): void"),
        "got: {}",
        hover["contents"]["value"]
    );
}

#[test]
fn definition_of_variable_use_jumps_to_declaration_same_file() {
    let output = session(&[req(
        10,
        "textDocument/definition",
        MAIN_URI,
        MAIN_SRC,
        "count",
        1,
    )]);
    let location = result_for(&output, 10).expect("definition result");
    assert_eq!(location["uri"], MAIN_URI);
    let decl_byte = MAIN_SRC.match_indices("count").next().expect("decl").0;
    let expected_start = position_at(MAIN_SRC, decl_byte);
    let expected_end = position_at(MAIN_SRC, decl_byte + "count".len());
    assert_eq!(
        range_of(location),
        (
            (i64::from(expected_start.0), i64::from(expected_start.1)),
            (i64::from(expected_end.0), i64::from(expected_end.1)),
        ),
        "definition range is the declaration name token"
    );
}

#[test]
fn definition_of_imported_class_jumps_cross_file() {
    let output = session(&[req(
        10,
        "textDocument/definition",
        MAIN_URI,
        MAIN_SRC,
        "Util",
        2,
    )]);
    let location = result_for(&output, 10).expect("definition result");
    assert_eq!(location["uri"], UTIL_URI, "definition lands in Util.as");
    let decl_byte = UTIL_SRC.match_indices("Util").next().expect("decl").0;
    let expected_start = position_at(UTIL_SRC, decl_byte);
    let expected_end = position_at(UTIL_SRC, decl_byte + "Util".len());
    assert_eq!(
        range_of(location),
        (
            (i64::from(expected_start.0), i64::from(expected_start.1)),
            (i64::from(expected_end.0), i64::from(expected_end.1)),
        ),
    );
}

#[test]
fn definition_on_declaration_returns_itself() {
    let output = session(&[req(
        10,
        "textDocument/definition",
        MAIN_URI,
        MAIN_SRC,
        "greet",
        0,
    )]);
    let location = result_for(&output, 10).expect("definition result");
    assert_eq!(location["uri"], MAIN_URI);
    let expected_start = pos_of(MAIN_SRC, "greet", 0);
    let (start, _) = range_of(location);
    assert_eq!(
        start,
        (i64::from(expected_start.0), i64::from(expected_start.1))
    );
}

#[test]
fn unknown_positions_answer_null() {
    let output = session(&[
        req(10, "textDocument/hover", MAIN_URI, MAIN_SRC, "missing", 0),
        req(
            11,
            "textDocument/definition",
            MAIN_URI,
            MAIN_SRC,
            "missing",
            0,
        ),
        req(12, "textDocument/hover", MAIN_URI, MAIN_SRC, "trace", 0),
        req(
            13,
            "textDocument/definition",
            MAIN_URI,
            MAIN_SRC,
            "trace",
            0,
        ),
        text_position_request(14, "textDocument/hover", MAIN_URI, 0, 0),
        text_position_request(15, "textDocument/hover", "file:///w/Never.as", 0, 0),
    ]);
    for id in [10, 11, 12, 13, 14, 15] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null"
        );
    }
}

#[test]
fn completion_at_value_use_offers_scope_names() {
    // Slice-2 era this answered null (identifier completion did
    // not exist); a bare-name use now completes its scope.
    let (line, character) = pos_of(MAIN_SRC, "count", 1);
    let output = session(&[text_position_request(
        10,
        "textDocument/completion",
        MAIN_URI,
        line,
        character,
    )]);
    let items = result_for(&output, 10)
        .expect("completion result")
        .as_array()
        .expect("item array");
    let labels: Vec<&str> = items
        .iter()
        .filter_map(|item| item["label"].as_str())
        .collect();
    for expected in ["count", "name", "upper", "greet", "Util", "Main"] {
        assert!(labels.contains(&expected), "{expected} in {labels:?}");
    }
}

#[test]
fn utf16_cursor_after_astral_character_resolves() {
    // The emoji is 1 char but 2 UTF-16 units (4 UTF-8 bytes); a
    // byte- or char-based cursor conversion lands elsewhere.
    let src = concat!(
        "package p {\n",
        "    public class C {\n",
        "        public function m():void {\n",
        "            var s: String = \"\u{1F600}\"; var x: int = 1;\n",
        "            trace(x);\n",
        "        }\n",
        "    }\n",
        "}\n",
    );
    let uri = "file:///w/C.as";
    let (line, character) = pos_of(src, "var x", 0);
    let character = character + 4; // onto the `x` itself ("var " is 4 units)
    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", src, 1));
    messages.push(text_position_request(
        10,
        "textDocument/hover",
        uri,
        line,
        character,
    ));
    messages.push(text_position_request(
        11,
        "textDocument/definition",
        uri,
        line,
        character,
    ));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    let hover = result_for(&output, 10).expect("hover result past emoji");
    assert!(
        hover_text(hover).contains("var x: int"),
        "got: {}",
        hover["contents"]["value"]
    );
    // The reported range is in UTF-16 units: the line prefix up to
    // `x` (emoji counts double), computed independently here.
    let line_text = src.lines().nth(3).expect("line 3");
    let prefix = &line_text[..line_text.find('x').expect("x in line")];
    let location = result_for(&output, 11).expect("definition result past emoji");
    let (start, _) = range_of(location);
    assert_eq!(start, (3, utf16_len(prefix)));
    assert_ne!(
        start.1,
        i64::try_from(prefix.chars().count()).expect("small"),
        "UTF-16 units, not chars (emoji counts 2)"
    );
}

#[test]
fn malformed_hover_params_answer_null() {
    let output = session(&[
        json!({"jsonrpc": "2.0", "id": 10, "method": "textDocument/hover", "params": {}}),
        json!({
            "jsonrpc": "2.0", "id": 11, "method": "textDocument/definition",
            "params": {"textDocument": {"uri": MAIN_URI}},
        }),
    ]);
    for id in [10, 11] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null"
        );
    }
}

//! Bare-name `textDocument/completion` (identifier and type
//! positions): locals/params, bare class members, imports,
//! same-package names, empty spots via the dummy splice, and
//! the `null` contexts (declaration names, strings).
//!
//! Members after `.` stay in `completion.rs`.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::harness::{did_open, opening, position_at, result_for, run_messages, shutdown_exit};

const MAIN_URI: &str = "file:///w/Main.as";
const UTIL_URI: &str = "file:///w/Util.as";
const SIBLING_URI: &str = "file:///w/Sibling.as";

const UTIL_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Util {\n",
    "        public function run():void {}\n",
    "    }\n",
    "}\n",
);

const SIBLING_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Sibling {\n",
    "        public function siblingMethod():void {}\n",
    "    }\n",
    "}\n",
);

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

fn completion_request(
    id: i64,
    uri: &str,
    line: u32,
    character: u32,
    context: Option<Value>,
) -> Value {
    let mut params = json!({
        "textDocument": {"uri": uri},
        "position": {"line": line, "character": character},
    });
    if let Some(context) = context {
        params["context"] = context;
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/completion",
        "params": params,
    })
}

/// Completion at the end of the `nth` occurrence of `needle`.
fn completion_at(id: i64, uri: &str, src: &str, needle: &str, nth: usize) -> Value {
    let (line, character) = pos_after(src, needle, nth);
    completion_request(id, uri, line, character, None)
}

/// Open Util + Sibling + one Main document, then run `extra`.
fn session(main_text: &str, extra: &[Value]) -> Vec<Value> {
    let mut messages = opening();
    messages.push(did_open(UTIL_URI, "actionscript3", UTIL_SRC, 1));
    messages.push(did_open(SIBLING_URI, "actionscript3", SIBLING_SRC, 1));
    messages.push(did_open(MAIN_URI, "actionscript3", main_text, 1));
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

fn items(output: &[Value], id: i64) -> Vec<Value> {
    result_for(output, id)
        .expect("completion result")
        .as_array()
        .expect("item array")
        .clone()
}

fn labels(items: &[Value]) -> BTreeSet<String> {
    items
        .iter()
        .filter_map(|item| item["label"].as_str().map(str::to_string))
        .collect()
}

fn item<'a>(items: &'a [Value], label: &str) -> &'a Value {
    items
        .iter()
        .find(|entry| entry["label"] == label)
        .unwrap_or_else(|| panic!("item {label} present"))
}

const MAIN_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        private var count: int;\n",
    "        public function m(u: Util):void {\n",
    "            var local: String;\n",
    "            local\n",
    "        }\n",
    "        public function other():void {}\n",
    "    }\n",
    "}\n",
);

#[test]
fn value_position_offers_params_locals_members_imports_and_package() {
    let (line, character) = pos_after(MAIN_SRC, "local\n", 0);
    let output = session(
        MAIN_SRC,
        &[
            completion_request(10, MAIN_URI, line, character, None),
            completion_request(
                11,
                MAIN_URI,
                line,
                character,
                Some(json!({"triggerKind": 1})),
            ),
        ],
    );
    for id in [10, 11] {
        let listed = items(&output, id);
        let names = labels(&listed);
        for expected in [
            "local", "u", "count", "m", "other", "Main", "Util", "Sibling",
        ] {
            assert!(names.contains(expected), "{expected} offered: {names:?}");
        }
        assert!(!names.contains("run"), "members need a receiver: {names:?}");
        assert!(!names.contains("trace"), "builtins excluded: {names:?}");
        assert_eq!(item(&listed, "local")["kind"], json!(6));
        assert_eq!(item(&listed, "local")["detail"], json!("var local: String"));
        assert_eq!(item(&listed, "u")["detail"], json!("u: Util"));
        assert_eq!(item(&listed, "Util")["kind"], json!(7));
        assert_eq!(item(&listed, "Util")["detail"], json!("public class Util"));
    }
}

const EMPTY_SPOT_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        private var count: int;\n",
    "        public function m(u: Util):void {\n",
    "            var local: String;\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn empty_spot_inside_function_offers_scope_via_dummy_splice() {
    // Cursor at the start of the empty line: nothing is typed
    // yet, so the splice creates the use the resolver seeds on.
    let output = session(
        EMPTY_SPOT_SRC,
        &[completion_at(
            10,
            MAIN_URI,
            EMPTY_SPOT_SRC,
            "var local: String;\n",
            0,
        )],
    );
    let names = labels(&items(&output, 10));
    for expected in ["local", "u", "count", "m", "Util"] {
        assert!(names.contains(expected), "{expected} offered: {names:?}");
    }
}

const TYPE_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        public function m():void {\n",
    "            var x: Ut\n",
    "        }\n",
    "    }\n",
    "}\n",
);

#[test]
fn type_position_offers_only_types() {
    let output = session(
        TYPE_SRC,
        &[completion_at(10, MAIN_URI, TYPE_SRC, "var x: Ut", 0)],
    );
    let listed = items(&output, 10);
    let names = labels(&listed);
    for expected in ["Util", "Main", "Sibling"] {
        assert!(names.contains(expected), "{expected} offered: {names:?}");
    }
    for entry in &listed {
        assert!(
            matches!(entry["kind"].as_i64(), Some(7 | 8)),
            "only class/interface kinds at a type position: {entry:?}"
        );
    }
    assert!(!names.contains("x"), "locals are not types: {names:?}");
}

#[test]
fn declaration_name_and_string_positions_answer_null() {
    let decl_src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public function helper():void {}\n",
        "    }\n",
        "}\n",
    );
    let decl_out = session(
        decl_src,
        &[completion_at(10, MAIN_URI, decl_src, "function hel", 0)],
    );
    assert!(
        result_for(&decl_out, 10).expect("result present").is_null(),
        "completing a declaration name answers null"
    );

    let string_src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public function m():void { trace(\"cou\"); }\n",
        "    }\n",
        "}\n",
    );
    let string_out = session(
        string_src,
        &[completion_at(11, MAIN_URI, string_src, "\"cou", 0)],
    );
    assert!(
        result_for(&string_out, 11)
            .expect("result present")
            .is_null(),
        "inside a string literal answers null"
    );
}

#[test]
fn unresolved_name_at_script_level_answers_empty_array() {
    let src = "missing;\n";
    let mut messages = opening();
    messages.push(did_open(MAIN_URI, "actionscript3", src, 1));
    messages.push(completion_at(10, MAIN_URI, src, "missing", 0));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert_eq!(
        items(&output, 10),
        Vec::<Value>::new(),
        "a value position whose scope holds only builtins answers []"
    );
}

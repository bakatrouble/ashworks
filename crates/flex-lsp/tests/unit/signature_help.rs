//! `textDocument/signatureHelp`: bare/member/`new` call sites,
//! active-parameter tracking (including the dummy-splice
//! repair and rest/clamp rules), and the `null` contexts.

use serde_json::{Value, json};

use crate::harness::{did_open, opening, position_at, result_for, run_messages, shutdown_exit};

const MAIN_URI: &str = "file:///w/Main.as";
const UTIL_URI: &str = "file:///w/Util.as";

const UTIL_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Util {\n",
    "        public function Util(size: int) {}\n",
    "        public function run(x: int, y: int):void {}\n",
    "    }\n",
    "    public class Empty {}\n",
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

fn signature_request(id: i64, uri: &str, line: u32, character: u32) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/signatureHelp",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": line, "character": character},
        },
    })
}

/// Signature help at the end of the `nth` occurrence of `needle`.
fn signature_at(id: i64, uri: &str, src: &str, needle: &str, nth: usize) -> Value {
    let (line, character) = pos_after(src, needle, nth);
    signature_request(id, uri, line, character)
}

/// Open Util plus one Main document, then run `extra`.
fn session(main_text: &str, extra: &[Value]) -> Vec<Value> {
    let mut messages = opening();
    messages.push(did_open(UTIL_URI, "actionscript3", UTIL_SRC, 1));
    messages.push(did_open(MAIN_URI, "actionscript3", main_text, 1));
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

fn signature(output: &[Value], id: i64) -> Value {
    let result = result_for(output, id).expect("signatureHelp result");
    result["signatures"][0].clone()
}

#[test]
fn bare_call_in_second_argument_reports_active_parameter_one() {
    let src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public function greet(name: String, punct: String = \"!\"): String { return name; }\n",
        "        public function m():void { greet(\"a\", \"b\"); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(src, &[signature_at(10, MAIN_URI, src, "greet(\"a\", ", 0)]);
    let sig = signature(&output, 10);
    assert_eq!(
        sig["label"],
        json!("public function greet(name: String, punct: String = \"!\"): String")
    );
    assert_eq!(
        sig["parameters"],
        json!([{"label": "name: String"}, {"label": "punct: String = \"!\""}])
    );
    let result = result_for(&output, 10).expect("result");
    assert_eq!(result["activeSignature"], json!(0));
    assert_eq!(result["activeParameter"], json!(1));
}

#[test]
fn member_call_on_typed_param_reports_its_signature() {
    let src = concat!(
        "package helpers {\n",
        "    import helpers.Util;\n",
        "    public class Main {\n",
        "        public function m(u: Util):void { u.run(1, 2); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(src, &[signature_at(10, MAIN_URI, src, "u.run(", 0)]);
    let sig = signature(&output, 10);
    assert_eq!(
        sig["label"],
        json!("public function run(x: int, y: int): void")
    );
    assert_eq!(
        result_for(&output, 10).expect("result")["activeParameter"],
        json!(0)
    );
    let output = session(src, &[signature_at(11, MAIN_URI, src, "u.run(1, ", 0)]);
    assert_eq!(
        result_for(&output, 11).expect("result")["activeParameter"],
        json!(1),
        "cursor in the second argument"
    );
}

#[test]
fn new_reports_explicit_then_implicit_constructor() {
    let src = concat!(
        "package helpers {\n",
        "    import helpers.Util;\n",
        "    import helpers.Empty;\n",
        "    public class Main {\n",
        "        public function m():void { var a: Util = new Util(3); var b: Empty = new Empty(); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(
        src,
        &[
            signature_at(10, MAIN_URI, src, "new Util(", 0),
            signature_at(11, MAIN_URI, src, "new Empty(", 0),
        ],
    );
    assert_eq!(
        signature(&output, 10)["label"],
        json!("public function Util(size: int)"),
        "explicit constructor"
    );
    let implicit = signature(&output, 11);
    assert_eq!(implicit["label"], json!("Empty()"), "implicit constructor");
    assert_eq!(implicit["parameters"], json!([]));
}

#[test]
fn nested_call_reports_innermost_site() {
    let src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public function inner(v: int):int { return v; }\n",
        "        public function outer(v: int):int { return v; }\n",
        "        public function m():void { outer(inner(1)); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(src, &[signature_at(10, MAIN_URI, src, "outer(inner(", 0)]);
    assert_eq!(
        signature(&output, 10)["label"],
        json!("public function inner(v: int): int")
    );
}

#[test]
fn active_parameter_clamps_beyond_declared_and_rest_stays_open() {
    let src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public function one(a: int):void {}\n",
        "        public function many(a: int, ...rest):void {}\n",
        "        public function m():void { one(1, 2); many(1, 2, 3); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(
        src,
        &[
            signature_at(10, MAIN_URI, src, "one(1, ", 0),
            signature_at(11, MAIN_URI, src, "many(1, 2, ", 0),
        ],
    );
    assert_eq!(
        result_for(&output, 10).expect("result")["activeParameter"],
        json!(0),
        "second argument of a one-parameter function clamps to the last parameter"
    );
    assert_eq!(
        result_for(&output, 11).expect("result")["activeParameter"],
        json!(2),
        "arguments after ...rest keep counting"
    );
}

#[test]
fn trailing_comma_mid_typing_repairs_via_dummy_splice() {
    // `greet("a", ` with nothing after the comma does not parse;
    // the splice makes the cursor argument the active one.
    let src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        public function greet(name: String, punct: String):void {}\n",
        "        public function m():void { greet(\"a\", ); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(src, &[signature_at(10, MAIN_URI, src, "greet(\"a\", ", 0)]);
    let result = result_for(&output, 10).expect("result");
    assert_eq!(result["activeParameter"], json!(1));
    assert_eq!(
        result["signatures"][0]["label"],
        json!("public function greet(name: String, punct: String): void")
    );
}

#[test]
fn outside_calls_and_unknown_callees_answer_null() {
    let src = concat!(
        "package helpers {\n",
        "    public class Main {\n",
        "        private var count: int;\n",
        "        public function m():void { trace(count); missing(1); }\n",
        "    }\n",
        "}\n",
    );
    let output = session(
        src,
        &[
            signature_at(10, MAIN_URI, src, "count", 0),
            signature_at(11, MAIN_URI, src, "missing(", 0),
            signature_at(12, MAIN_URI, src, "trace(", 0),
        ],
    );
    for id in [10, 11, 12] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id}: outside a call / unknown callee / builtin answers null"
        );
    }
}

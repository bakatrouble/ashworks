//! Member completion: typed receivers (parameters, locals,
//! class names, `this`), inherited/interface members, static
//! vs instance filtering, private access, trigger contexts,
//! and the `null` vs `[]` conventions.
//!
//! Each Main fixture carries exactly one incomplete probe line
//! (the realistic mid-typing shape): the server splices a
//! dummy identifier at the cursor, so other incomplete lines
//! would still leave the document unparseable.

use serde_json::{Value, json};

use crate::harness::{did_open, opening, position_at, result_for, run_messages, shutdown_exit};

const MAIN_URI: &str = "file:///w/Main.as";
const UTIL_URI: &str = "file:///w/Util.as";

const MAIN_HEAD: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        private var util: Util;\n",
    "        private var untyped;\n",
    "        public function m(u: Util):void {\n",
);

const MAIN_TAIL: &str = concat!("        }\n", "    }\n", "}\n");

/// A Main document whose method body is the given probe lines.
fn main_src(probe: &str) -> String {
    format!("{MAIN_HEAD}{probe}{MAIN_TAIL}")
}

const LOCAL_SRC: &str = concat!(
    "package helpers {\n",
    "    import helpers.Util;\n",
    "    public class Main {\n",
    "        public function m(u: Util):void { u.run(); }\n",
    "        public function n():void { var local: Util; local. }\n",
    "    }\n",
    "}\n",
);

const UTIL_SRC: &str = concat!(
    "package helpers {\n",
    "    public class Base {\n",
    "        public var baseField: int;\n",
    "        public function baseMethod():void {}\n",
    "        private function baseSecret():void {}\n",
    "        public static var baseStatic: int;\n",
    "    }\n",
    "    public class Util extends Base implements Named {\n",
    "        public static var instances: int;\n",
    "        public static function create(): Util { return new Util(); }\n",
    "        private var secret: int;\n",
    "        public var count: int = 0;\n",
    "        public const limit: int = 10;\n",
    "        public function Util() {}\n",
    "        public function run():void {}\n",
    "        public function get label(): String { return \"\"; }\n",
    "        public function set label(v: String):void {}\n",
    "    }\n",
    "    public interface Named {\n",
    "        function namedMethod():void;\n",
    "    }\n",
    "}\n",
);

/// Open Util plus one Main-shaped document, then run `extra`.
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

fn items(output: &[Value], id: i64) -> Vec<Value> {
    result_for(output, id)
        .expect("completion result")
        .as_array()
        .expect("item array")
        .clone()
}

/// `[label, kind]` per item, for exact-order asserts.
fn labels_kinds(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .map(|item| json!([item["label"], item["kind"]]))
        .collect()
}

fn detail_of<'a>(items: &'a [Value], label: &str) -> &'a str {
    items
        .iter()
        .find(|item| item["label"] == label)
        .and_then(|item| item["detail"].as_str())
        .expect("item with detail")
}

/// The instance-member list of `helpers.Util` (own, base,
/// interface; statics/private/ctor excluded, get/set merged).
fn util_instance_labels() -> Vec<Value> {
    vec![
        json!(["count", 5]),
        json!(["limit", 21]),
        json!(["run", 2]),
        json!(["label", 10]),
        json!(["baseField", 5]),
        json!(["baseMethod", 2]),
        json!(["namedMethod", 2]),
    ]
}

#[test]
fn typed_param_receiver_lists_members_inherited_and_interface() {
    // One incomplete probe line per document: the dummy splice
    // repairs only the cursor spot, so a second incomplete line
    // would leave the document unparseable for the other request.
    let dot_src = main_src("            u.\n");
    let dot_out = session(&dot_src, &[completion_at(10, MAIN_URI, &dot_src, "u.", 0)]);
    let partial_src = main_src("            u.ru\n");
    let partial_out = session(
        &partial_src,
        &[completion_at(11, MAIN_URI, &partial_src, "u.ru", 0)],
    );
    let expected = util_instance_labels();
    assert_eq!(labels_kinds(&items(&dot_out, 10)), expected);
    assert_eq!(
        labels_kinds(&items(&partial_out, 11)),
        expected,
        "a partial identifier after the dot returns the same full list"
    );
    let listed = items(&dot_out, 10);
    assert_eq!(detail_of(&listed, "run"), "public function run(): void");
    assert_eq!(detail_of(&listed, "count"), "public var count: int");
    assert_eq!(
        detail_of(&listed, "label"),
        "public function get label(): String"
    );
    assert_eq!(
        detail_of(&listed, "namedMethod"),
        "function namedMethod(): void"
    );
}

#[test]
fn trigger_context_dot_and_invoked_both_complete() {
    let src = main_src("            u.\n");
    let (line, character) = pos_after(&src, "u.", 0);
    let output = session(
        &src,
        &[
            completion_request(
                10,
                MAIN_URI,
                line,
                character,
                Some(json!({"triggerKind": 2, "triggerCharacter": "."})),
            ),
            completion_request(
                11,
                MAIN_URI,
                line,
                character,
                Some(json!({"triggerKind": 1})),
            ),
        ],
    );
    assert_eq!(labels_kinds(&items(&output, 10)), util_instance_labels());
    assert_eq!(labels_kinds(&items(&output, 11)), util_instance_labels());
}

#[test]
fn typed_local_receiver_matches_param_listing() {
    let output = session(
        LOCAL_SRC,
        &[completion_at(10, MAIN_URI, LOCAL_SRC, "local.", 0)],
    );
    assert_eq!(labels_kinds(&items(&output, 10)), util_instance_labels());
}

#[test]
fn this_receiver_lists_enclosing_class_members_including_private() {
    let src = main_src("            this.\n");
    let output = session(&src, &[completion_at(10, MAIN_URI, &src, "this.", 0)]);
    assert_eq!(
        labels_kinds(&items(&output, 10)),
        vec![json!(["util", 5]), json!(["untyped", 5]), json!(["m", 2]),],
        "private members of the enclosing class are included"
    );
}

#[test]
fn class_name_receiver_lists_statics_only() {
    let src = main_src("            Util.\n");
    let output = session(&src, &[completion_at(10, MAIN_URI, &src, "Util.", 0)]);
    let listed = items(&output, 10);
    assert_eq!(
        labels_kinds(&listed),
        vec![
            json!(["instances", 5]),
            json!(["create", 2]),
            json!(["baseStatic", 5]),
        ],
        "own statics, then inherited statics; no instance members"
    );
    assert_eq!(
        detail_of(&listed, "create"),
        "public static function create(): Util"
    );
}

#[test]
fn unresolvable_receivers_answer_null() {
    let untyped_src = main_src("            untyped.\n");
    let untyped = session(
        &untyped_src,
        &[completion_at(10, MAIN_URI, &untyped_src, "untyped.", 0)],
    );
    assert!(
        result_for(&untyped, 10).expect("result present").is_null(),
        "untyped receiver"
    );
    let missing_src = main_src("            missing.\n");
    let missing = session(
        &missing_src,
        &[completion_at(10, MAIN_URI, &missing_src, "missing.", 0)],
    );
    assert!(
        result_for(&missing, 10).expect("result present").is_null(),
        "unknown receiver"
    );
}

#[test]
fn non_member_context_and_wrong_trigger_answer_null() {
    let src = main_src("            u.\n");
    let (line, character) = pos_after(&src, "u.", 0);
    let output = session(
        &src,
        &[
            completion_at(10, MAIN_URI, &src, "void {", 0),
            completion_request(
                11,
                MAIN_URI,
                line,
                character,
                Some(json!({"triggerKind": 2, "triggerCharacter": ":"})),
            ),
        ],
    );
    for id in [10, 11] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null (no dot / wrong trigger character)"
        );
    }
}

const EMPTY_SRC: &str = concat!(
    "package p {\n",
    "    public class Empty {}\n",
    "    public class User {\n",
    "        public function m(e: Empty):void { e. }\n",
    "    }\n",
    "}\n",
);

#[test]
fn empty_class_answers_empty_array_and_malformed_answer_null() {
    let empty_uri = "file:///w/Empty.as";
    let mxml_uri = "file:///w/View.mxml";
    let mut messages = opening();
    messages.push(did_open(empty_uri, "actionscript3", EMPTY_SRC, 1));
    messages.push(did_open(
        mxml_uri,
        "mxml",
        "<mx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" />\n",
        1,
    ));
    messages.push(completion_at(10, empty_uri, EMPTY_SRC, "e.", 0));
    messages.push(completion_request(11, mxml_uri, 0, 0, None));
    messages.push(completion_request(12, "file:///w/Never.as", 0, 0, None));
    messages.push(json!({
        "jsonrpc": "2.0", "id": 13, "method": "textDocument/completion",
        "params": {},
    }));
    messages.push(json!({
        "jsonrpc": "2.0", "id": 14, "method": "textDocument/completion",
        "params": {"textDocument": {"uri": MAIN_URI}},
    }));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert_eq!(
        items(&output, 10),
        Vec::<Value>::new(),
        "resolvable receiver with no members answers [], not null"
    );
    for id in [11, 12, 13, 14] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null (MXML / unknown / malformed)"
        );
    }
}

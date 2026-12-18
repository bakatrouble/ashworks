//! Find-references over open ActionScript documents: declaration
//! plus every resolver-verified use (same-file and cross-file),
//! `includeDeclaration` handling, string/comment/confusable
//! filtering, and `null` for unresolvable positions.

use serde_json::{Value, json};

use crate::harness::{
    did_open, opening, range_of, result_for, run_messages, shutdown_exit, utf16_len,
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
    "            greet(name);\n",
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

/// Expected `Location` for the `nth` occurrence of `needle`.
fn location(uri: &str, src: &str, needle: &str, nth: usize) -> Value {
    let at = src
        .match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at)
        .expect("needle occurrence exists");
    let (start_line, start_char) = position_at(src, at);
    let (end_line, end_char) = position_at(src, at + needle.len());
    json!({
        "uri": uri,
        "range": {
            "start": {"line": start_line, "character": start_char},
            "end": {"line": end_line, "character": end_char},
        },
    })
}

/// A `textDocument/references` request; `include_declaration`
/// `None` omits the `context` object entirely.
fn refs_request(
    id: i64,
    uri: &str,
    line: u32,
    character: u32,
    include_declaration: Option<bool>,
) -> Value {
    let mut params = json!({
        "textDocument": {"uri": uri},
        "position": {"line": line, "character": character},
    });
    if let Some(include) = include_declaration {
        params["context"] = json!({"includeDeclaration": include});
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/references",
        "params": params,
    })
}

/// References request at the `nth` occurrence of `needle`.
fn refs_at(
    id: i64,
    uri: &str,
    src: &str,
    needle: &str,
    nth: usize,
    include_declaration: Option<bool>,
) -> Value {
    let (line, character) = pos_of(src, needle, nth);
    refs_request(id, uri, line, character, include_declaration)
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

fn locations(output: &[Value], id: i64) -> Vec<Value> {
    result_for(output, id)
        .expect("references result")
        .as_array()
        .expect("location array")
        .clone()
}

#[test]
fn references_from_use_include_declaration_and_all_uses() {
    let output = session(&[refs_at(10, MAIN_URI, MAIN_SRC, "count", 1, Some(true))]);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(MAIN_URI, MAIN_SRC, "count", 0),
            location(MAIN_URI, MAIN_SRC, "count", 1),
        ]
    );
}

#[test]
fn references_from_declaration_matches_use_query() {
    let output = session(&[
        refs_at(10, MAIN_URI, MAIN_SRC, "count", 0, Some(true)),
        refs_at(11, MAIN_URI, MAIN_SRC, "count", 1, Some(true)),
    ]);
    assert_eq!(locations(&output, 10), locations(&output, 11));
    assert_eq!(locations(&output, 10).len(), 2);
}

#[test]
fn references_exclude_declaration_when_context_false() {
    let output = session(&[refs_at(10, MAIN_URI, MAIN_SRC, "count", 1, Some(false))]);
    assert_eq!(
        locations(&output, 10),
        vec![location(MAIN_URI, MAIN_SRC, "count", 1)]
    );
}

#[test]
fn references_without_context_defaults_to_include_declaration() {
    let output = session(&[refs_at(10, MAIN_URI, MAIN_SRC, "count", 1, None)]);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(MAIN_URI, MAIN_SRC, "count", 0),
            location(MAIN_URI, MAIN_SRC, "count", 1),
        ]
    );
}

#[test]
fn references_for_parameter_include_declaration_and_uses() {
    let output = session(&[refs_at(10, MAIN_URI, MAIN_SRC, "name", 1, Some(true))]);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(MAIN_URI, MAIN_SRC, "name", 0),
            location(MAIN_URI, MAIN_SRC, "name", 1),
            location(MAIN_URI, MAIN_SRC, "name", 2),
        ]
    );
}

#[test]
fn references_for_imported_class_span_open_documents() {
    // URI order (Main.as before Util.as), then offset order:
    // the import, the type use, the `new` use, the declaration.
    let output = session(&[refs_at(10, MAIN_URI, MAIN_SRC, "Util", 2, Some(true))]);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(MAIN_URI, MAIN_SRC, "Util", 0),
            location(MAIN_URI, MAIN_SRC, "Util", 1),
            location(MAIN_URI, MAIN_SRC, "Util", 2),
            location(UTIL_URI, UTIL_SRC, "Util", 0),
        ]
    );
}

#[test]
fn references_for_cross_file_method_call() {
    let output = session(&[
        refs_at(10, MAIN_URI, MAIN_SRC, "run", 0, Some(true)),
        refs_at(11, MAIN_URI, MAIN_SRC, "run", 0, Some(false)),
    ]);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(MAIN_URI, MAIN_SRC, "run", 0),
            location(UTIL_URI, UTIL_SRC, "run", 0),
        ]
    );
    assert_eq!(
        locations(&output, 11),
        vec![location(MAIN_URI, MAIN_SRC, "run", 0)]
    );
}

#[test]
fn references_ignore_string_and_comment_occurrences() {
    let src = concat!(
        "package p {\n",
        "    public class C {\n",
        "        private var total: int = 0;\n",
        "        public function m():void {\n",
        "            trace(total);\n",
        "            trace(\"total\");\n",
        "            // total mentioned in a comment\n",
        "        }\n",
        "    }\n",
        "}\n",
    );
    let uri = "file:///w/C.as";
    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", src, 1));
    messages.push(refs_at(10, uri, src, "total", 1, Some(true)));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(uri, src, "total", 0),
            location(uri, src, "total", 1),
        ],
        "string and comment spellings are not references"
    );
    // Ranges are the occurrence tokens themselves.
    let found = locations(&output, 10);
    let (start, end) = range_of(&found[1]);
    let (line, character) = pos_of(src, "total", 1);
    assert_eq!(start, (i64::from(line), i64::from(character)));
    assert_eq!(end, (i64::from(line), i64::from(character) + 5));
}

#[test]
fn references_for_external_import_anchor_at_import_binding() {
    // `External` has no open declaring document: the seed
    // resolves to the import binding (as definition does), and
    // every `External` token resolving to that binding counts,
    // import statement included.
    let src = concat!(
        "package helpers {\n",
        "    import External;\n",
        "    public class Main2 {\n",
        "        public function m():void {\n",
        "            var e: External = new External();\n",
        "        }\n",
        "    }\n",
        "}\n",
    );
    let uri = "file:///w/Main2.as";
    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", src, 1));
    messages.push(refs_at(10, uri, src, "External", 2, Some(true)));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(uri, src, "External", 0),
            location(uri, src, "External", 1),
            location(uri, src, "External", 2),
        ]
    );
}

#[test]
fn references_include_member_reads_on_typed_and_this_receivers() {
    // Both receiver shapes record uses the resolver can type:
    // `this.value` (enclosing class) and `h.value` (`h: Holder`).
    // Dynamic/untyped receivers resolve nowhere (see the
    // string/comment test for same-spelling filtering).
    let src = concat!(
        "package p {\n",
        "    public class Holder {\n",
        "        public var value: int = 0;\n",
        "        public function m():void { trace(this.value); }\n",
        "    }\n",
        "    public class Other {\n",
        "        public function n(h: Holder):void { trace(h.value); }\n",
        "    }\n",
        "}\n",
    );
    let uri = "file:///w/Holder.as";
    let mut messages = opening();
    messages.push(did_open(uri, "actionscript3", src, 1));
    messages.push(refs_at(10, uri, src, "value", 0, Some(true)));
    messages.push(refs_at(11, uri, src, "value", 2, Some(true)));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    assert_eq!(
        locations(&output, 10),
        vec![
            location(uri, src, "value", 0),
            location(uri, src, "value", 1),
            location(uri, src, "value", 2),
        ],
        "declaration plus the `this.value` and `h.value` uses"
    );
    assert_eq!(locations(&output, 11), locations(&output, 10));
}

#[test]
fn references_unresolvable_positions_answer_null() {
    let mxml_uri = "file:///w/View.mxml";
    let mxml_src = "<mx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" />\n";
    let mut messages = opening();
    messages.push(did_open(UTIL_URI, "actionscript3", UTIL_SRC, 1));
    messages.push(did_open(MAIN_URI, "actionscript3", MAIN_SRC, 1));
    messages.push(did_open(mxml_uri, "mxml", mxml_src, 1));
    messages.push(refs_at(10, MAIN_URI, MAIN_SRC, "trace", 0, Some(true)));
    messages.push(refs_request(11, MAIN_URI, 999, 0, Some(true)));
    messages.push(refs_request(12, "file:///w/Never.as", 0, 0, Some(true)));
    messages.push(refs_request(13, mxml_uri, 0, 0, Some(true)));
    messages.push(json!({
        "jsonrpc": "2.0", "id": 14, "method": "textDocument/references",
        "params": {},
    }));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0);
    for id in [10, 11, 12, 13, 14] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null"
        );
    }
}

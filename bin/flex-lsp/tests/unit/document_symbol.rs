//! Document symbols over open ActionScript documents:
//! hierarchical outlines (nesting, kinds, details, ranges) and
//! the flat form for clients without hierarchical support.

use serde_json::{Value, json};

use crate::harness::{
    assert_symbol_contained, did_open, find_symbol, opening, result_for, run_messages,
    shutdown_exit, symbol_node, symbol_range_pair, symbol_skeleton, token_range, utf16_len,
};

const WIDGET_URI: &str = "file:///w/Widget.as";

const WIDGET_SRC: &str = concat!(
    "package demo {\n",
    "    import demo.Base;\n",
    "    namespace meta = \"urn:meta\";\n",
    "    public class Widget extends Base implements Drawable {\n",
    "        public static const MAX: int = 10;\n",
    "        private var count: int = 0, total: int;\n",
    "        public function Widget() {}\n",
    "        public function get label(): String { return \"\"; }\n",
    "        public function set label(v: String):void {}\n",
    "        public function draw(ctx: Context):void {\n",
    "            var s: String = \"\u{1F600}\"; var local: int = 1;\n",
    "            function helper():void {}\n",
    "            trace(local);\n",
    "        }\n",
    "    }\n",
    "    interface Drawable {\n",
    "        function draw(ctx: Context):void;\n",
    "        function get label(): String;\n",
    "    }\n",
    "    var topVar: int;\n",
    "    const TOP: int = 1;\n",
    "    function topFn():void {}\n",
    "}\n",
);

/// `initialize` advertising hierarchical document symbols.
fn initialize_hierarchical() -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {"processId": null, "rootUri": "file:///w", "capabilities": {
            "textDocument": {"documentSymbol": {"hierarchicalDocumentSymbolSupport": true}},
        }},
    })
}

/// Run a session opening `docs` ((uri, languageId, text) triples)
/// then `extra`, under the given opening messages.
fn session(
    opening_messages: Vec<Value>,
    docs: &[(&str, &str, &str)],
    extra: &[Value],
) -> Vec<Value> {
    let mut messages = opening_messages;
    for &(uri, language_id, text) in docs {
        messages.push(did_open(uri, language_id, text, 1));
    }
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

fn hierarchical_session(docs: &[(&str, &str, &str)], extra: &[Value]) -> Vec<Value> {
    session(
        vec![
            initialize_hierarchical(),
            json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        ],
        docs,
        extra,
    )
}

fn symbols_request(id: i64, uri: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/documentSymbol",
        "params": {"textDocument": {"uri": uri}},
    })
}

fn symbols(output: &[Value], id: i64) -> Vec<Value> {
    result_for(output, id)
        .expect("documentSymbol result")
        .as_array()
        .expect("symbol array")
        .clone()
}

/// Every symbol name in the tree, depth-first.
fn all_names(symbols: &[Value], out: &mut Vec<String>) {
    for symbol in symbols {
        out.push(symbol["name"].as_str().expect("name").to_string());
        if let Some(children) = symbol["children"].as_array() {
            all_names(children, out);
        }
    }
}

#[test]
fn hierarchical_outline_nests_members_and_locals() {
    let output = hierarchical_session(
        &[(WIDGET_URI, "actionscript3", WIDGET_SRC)],
        &[symbols_request(10, WIDGET_URI)],
    );
    let outline = symbols(&output, 10);
    assert_eq!(
        symbol_skeleton(&outline),
        Value::Array(vec![
            symbol_node("meta", 3, vec![]),
            symbol_node(
                "Widget",
                5,
                vec![
                    symbol_node("MAX", 14, vec![]),
                    symbol_node("count", 8, vec![]),
                    symbol_node("total", 8, vec![]),
                    symbol_node("Widget", 9, vec![]),
                    symbol_node("label", 7, vec![]),
                    symbol_node("label", 7, vec![]),
                    symbol_node(
                        "draw",
                        6,
                        vec![
                            symbol_node("s", 13, vec![]),
                            symbol_node("local", 13, vec![]),
                            symbol_node("helper", 12, vec![]),
                        ],
                    ),
                ],
            ),
            symbol_node(
                "Drawable",
                11,
                vec![
                    symbol_node("draw", 6, vec![]),
                    symbol_node("label", 7, vec![])
                ]
            ),
            symbol_node("topVar", 13, vec![]),
            symbol_node("TOP", 14, vec![]),
            symbol_node("topFn", 12, vec![]),
        ])
    );
    for symbol in &outline {
        assert_symbol_contained(symbol);
    }
    // Parameters produce no symbols.
    let mut names = Vec::new();
    all_names(&outline, &mut names);
    assert!(
        !names.iter().any(|name| name == "ctx"),
        "params excluded: {names:?}"
    );
}

#[test]
fn hierarchical_details_and_selection_ranges() {
    let output = hierarchical_session(
        &[(WIDGET_URI, "actionscript3", WIDGET_SRC)],
        &[symbols_request(10, WIDGET_URI)],
    );
    let outline = symbols(&output, 10);
    let widget = find_symbol(&outline, &["Widget"], 0);
    assert_eq!(widget["detail"], "extends Base implements Drawable");
    assert_eq!(
        symbol_range_pair(widget, "selectionRange"),
        token_range(WIDGET_SRC, "Widget", 0)
    );
    assert_eq!(
        symbol_range_pair(widget, "range").0,
        token_range(WIDGET_SRC, "class", 0).0,
        "class range starts at the class keyword"
    );
    assert!(widget.get("detail").is_some());
    let drawable = find_symbol(&outline, &["Drawable"], 0);
    assert!(
        drawable.get("detail").is_none(),
        "no bases, no detail: {drawable:?}"
    );
    let draw = find_symbol(&outline, &["Drawable", "draw"], 0);
    assert_eq!(draw["detail"], ": void");
    assert_eq!(
        symbol_range_pair(draw, "range"),
        token_range(WIDGET_SRC, "function draw(ctx: Context):void", 1),
        "interface method range spans its whole signature"
    );
    let label = find_symbol(&outline, &["Widget", "label"], 0);
    assert_eq!(label["detail"], ": String");
    assert_eq!(
        symbol_range_pair(label, "selectionRange"),
        token_range(WIDGET_SRC, "label", 0)
    );
    let meta = find_symbol(&outline, &["meta"], 0);
    assert_eq!(
        symbol_range_pair(meta, "selectionRange"),
        token_range(WIDGET_SRC, "meta", 0)
    );
    assert_eq!(
        symbol_range_pair(meta, "range").0,
        token_range(WIDGET_SRC, "namespace", 0).0
    );
}

#[test]
fn hierarchical_var_and_local_ranges() {
    let output = hierarchical_session(
        &[(WIDGET_URI, "actionscript3", WIDGET_SRC)],
        &[symbols_request(10, WIDGET_URI)],
    );
    let outline = symbols(&output, 10);
    let count = find_symbol(&outline, &["Widget", "count"], 0);
    assert_eq!(count["detail"], ": int");
    let total = find_symbol(&outline, &["Widget", "total"], 0);
    assert_eq!(
        symbol_range_pair(count, "range"),
        symbol_range_pair(total, "range")
    );
    let local = find_symbol(&outline, &["Widget", "draw", "local"], 0);
    assert_eq!(
        symbol_range_pair(local, "selectionRange"),
        token_range(WIDGET_SRC, "local", 0)
    );
    // The emoji earlier on the same line counts as 2 UTF-16 units.
    let line_text = WIDGET_SRC.lines().nth(10).expect("emoji line");
    let prefix = &line_text[..line_text.find("local").expect("local in line")];
    let (start, _) = symbol_range_pair(local, "selectionRange");
    assert_eq!(start.1, utf16_len(prefix));
    assert_ne!(
        start.1,
        i64::try_from(prefix.chars().count()).expect("small")
    );
}

#[test]
fn interface_extends_and_package_private_declarations() {
    let src = concat!(
        "package priv {\n",
        "    interface Shape extends Named {\n",
        "        function area():Number;\n",
        "    }\n",
        "    class Internal {\n",
        "        var hidden: int;\n",
        "        function secret():void {}\n",
        "    }\n",
        "}\n",
    );
    let uri = "file:///w/Priv.as";
    let output = hierarchical_session(&[(uri, "actionscript3", src)], &[symbols_request(10, uri)]);
    let outline = symbols(&output, 10);
    assert_eq!(
        symbol_skeleton(&outline),
        Value::Array(vec![
            symbol_node("Shape", 11, vec![symbol_node("area", 6, vec![])]),
            symbol_node(
                "Internal",
                5,
                vec![
                    symbol_node("hidden", 8, vec![]),
                    symbol_node("secret", 6, vec![])
                ]
            ),
        ])
    );
    let shape = find_symbol(&outline, &["Shape"], 0);
    assert_eq!(shape["detail"], "extends Named");
    assert_eq!(
        find_symbol(&outline, &["Shape", "area"], 0)["detail"],
        ": Number"
    );
}

#[test]
fn script_style_top_level_declarations() {
    let src = concat!(
        "var scriptVar: int = 0;\n",
        "function scriptFn():void {}\n",
        "class ScriptClass {\n",
        "    function m():void {}\n",
        "}\n",
    );
    let uri = "file:///w/Script.as";
    let output = hierarchical_session(&[(uri, "actionscript3", src)], &[symbols_request(10, uri)]);
    assert_eq!(
        symbol_skeleton(&symbols(&output, 10)),
        Value::Array(vec![
            symbol_node("scriptVar", 13, vec![]),
            symbol_node("scriptFn", 12, vec![]),
            symbol_node("ScriptClass", 5, vec![symbol_node("m", 6, vec![])]),
        ])
    );
}

#[test]
fn flat_form_when_client_lacks_hierarchical_support() {
    // The harness `opening()` initialize advertises no
    // hierarchical support, so the answer is SymbolInformation[].
    let output = session(
        opening(),
        &[(WIDGET_URI, "actionscript3", WIDGET_SRC)],
        &[symbols_request(10, WIDGET_URI)],
    );
    let flat = symbols(&output, 10);
    let names: Vec<&str> = flat
        .iter()
        .map(|s| s["name"].as_str().expect("name"))
        .collect();
    assert_eq!(
        names,
        vec![
            "meta", "Widget", "MAX", "count", "total", "Widget", "label", "label", "draw", "s",
            "local", "helper", "Drawable", "draw", "label", "topVar", "TOP", "topFn",
        ]
    );
    let meta = &flat[0];
    assert!(meta.get("containerName").is_none(), "top-level: {meta:?}");
    assert_eq!(meta["location"]["uri"], WIDGET_URI);
    assert_eq!(
        meta["location"]["range"]["start"],
        json!({"line": 2, "character": 14}),
        "flat location range is the selection (name) range"
    );
    let max = &flat[2];
    assert_eq!(max["containerName"], "Widget");
    let local = flat
        .iter()
        .find(|s| s["name"] == "local")
        .expect("local entry");
    assert_eq!(local["containerName"], "draw", "immediate container only");
    assert!(
        flat.iter().all(|s| s.get("children").is_none()),
        "flat entries have no children"
    );
}

#[test]
fn empty_document_answers_empty_array() {
    let uri = "file:///w/Empty.as";
    let output = hierarchical_session(
        &[(uri, "actionscript3", "package p {}\n")],
        &[symbols_request(10, uri)],
    );
    assert_eq!(symbols(&output, 10).len(), 0);
}

#[test]
fn malformed_mxml_unknown_and_bad_params_answer_null() {
    let broken_uri = "file:///w/Broken.as";
    let mxml_uri = "file:///w/View.mxml";
    let output = hierarchical_session(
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
            symbols_request(10, broken_uri),
            symbols_request(11, mxml_uri),
            symbols_request(12, "file:///w/Never.as"),
            json!({
                "jsonrpc": "2.0", "id": 13, "method": "textDocument/documentSymbol",
                "params": {},
            }),
        ],
    );
    for id in [10, 11, 12, 13] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null"
        );
    }
}

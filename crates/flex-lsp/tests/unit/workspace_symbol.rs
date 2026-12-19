//! Workspace symbols over all open ActionScript documents:
//! case-insensitive substring query matching, empty-query
//! listing, URI-then-offset ordering, container names, and
//! exclusion of MXML/unparseable documents.

use serde_json::{Value, json};

use crate::harness::{did_open, opening, result_for, run_messages, shutdown_exit, token_range};

const ALPHA_URI: &str = "file:///w/Alpha.as";
const BETA_URI: &str = "file:///w/Beta.as";

const ALPHA_SRC: &str = concat!(
    "package demo {\n",
    "    public class Alpha {\n",
    "        public var alphaCount: int;\n",
    "        public function Alpha() {}\n",
    "        public function resetAlpha():void {\n",
    "            var alphaLocal: int = 0;\n",
    "        }\n",
    "    }\n",
    "    function alphaTop():void {}\n",
    "}\n",
);

const BETA_SRC: &str = concat!(
    "package demo {\n",
    "    public class Beta {\n",
    "        public var betaCount: int;\n",
    "        public function alphaMethod():void {}\n",
    "    }\n",
    "    interface NamedAlpha {\n",
    "        function alphaFace():void;\n",
    "    }\n",
    "}\n",
);

/// Open every fixture (deliberately not in URI order), then run
/// `extra` requests.
fn session(extra: &[Value]) -> Vec<Value> {
    let mut messages = opening();
    messages.push(did_open(BETA_URI, "actionscript3", BETA_SRC, 1));
    messages.push(did_open(
        "file:///w/Broken.as",
        "actionscript3",
        "package p { public class alphaBroken { public function m( { } } }\n",
        1,
    ));
    messages.push(did_open(
        "file:///w/View.mxml",
        "mxml",
        "<mx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" alpha=\"x\" />\n",
        1,
    ));
    messages.push(did_open(ALPHA_URI, "actionscript3", ALPHA_SRC, 1));
    messages.extend(extra.iter().cloned());
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    output
}

fn ws_request(id: i64, params: &Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "workspace/symbol",
        "params": params,
    })
}

fn ws_query(id: i64, query: &str) -> Value {
    ws_request(id, &json!({"query": query}))
}

fn entries(output: &[Value], id: i64) -> Vec<Value> {
    result_for(output, id)
        .expect("workspace/symbol result")
        .as_array()
        .expect("symbol array")
        .clone()
}

/// `[uri, name, kind, containerName]` per entry (`null` when
/// the entry has no container), for exact-order asserts.
fn summary(entries: &[Value]) -> Vec<Value> {
    entries
        .iter()
        .map(|entry| {
            json!([
                entry["location"]["uri"],
                entry["name"],
                entry["kind"],
                entry["containerName"],
            ])
        })
        .collect()
}

#[test]
fn empty_query_lists_all_open_as_symbols_in_uri_then_offset_order() {
    let output = session(&[ws_query(10, "")]);
    assert_eq!(
        summary(&entries(&output, 10)),
        vec![
            json!([ALPHA_URI, "Alpha", 5, null]),
            json!([ALPHA_URI, "alphaCount", 8, "Alpha"]),
            json!([ALPHA_URI, "Alpha", 9, "Alpha"]),
            json!([ALPHA_URI, "resetAlpha", 6, "Alpha"]),
            json!([ALPHA_URI, "alphaLocal", 13, "resetAlpha"]),
            json!([ALPHA_URI, "alphaTop", 12, null]),
            json!([BETA_URI, "Beta", 5, null]),
            json!([BETA_URI, "betaCount", 8, "Beta"]),
            json!([BETA_URI, "alphaMethod", 6, "Beta"]),
            json!([BETA_URI, "NamedAlpha", 11, null]),
            json!([BETA_URI, "alphaFace", 6, "NamedAlpha"]),
        ],
        "URI order despite Beta opening first; MXML/unparseable excluded"
    );
}

#[test]
fn query_filters_case_insensitive_substring() {
    let output = session(&[
        ws_query(10, "ALPHA"),
        ws_query(11, "alphaC"),
        ws_query(12, "reset"),
        ws_query(13, "zzz"),
        ws_query(14, " alpha"),
    ]);
    let names = |id: i64| -> Vec<Value> {
        entries(&output, id)
            .iter()
            .map(|entry| json!([entry["location"]["uri"], entry["name"]]))
            .collect()
    };
    assert_eq!(
        names(10),
        vec![
            json!([ALPHA_URI, "Alpha"]),
            json!([ALPHA_URI, "alphaCount"]),
            json!([ALPHA_URI, "Alpha"]),
            json!([ALPHA_URI, "resetAlpha"]),
            json!([ALPHA_URI, "alphaLocal"]),
            json!([ALPHA_URI, "alphaTop"]),
            json!([BETA_URI, "alphaMethod"]),
            json!([BETA_URI, "NamedAlpha"]),
            json!([BETA_URI, "alphaFace"]),
        ],
        "case-insensitive: Beta/betaCount do not match ALPHA"
    );
    assert_eq!(
        names(11),
        vec![json!([ALPHA_URI, "alphaCount"])],
        "substring, not prefix: Alpha/resetAlpha end at `alpha`, no trailing c"
    );
    assert_eq!(names(12), vec![json!([ALPHA_URI, "resetAlpha"])]);
    assert!(
        entries(&output, 13).is_empty(),
        "no matches answers [], not null"
    );
    assert!(
        entries(&output, 14).is_empty(),
        "query is used verbatim (no trimming)"
    );
}

#[test]
fn container_name_and_location_for_nested_symbols() {
    let output = session(&[ws_query(10, "alphaLocal"), ws_query(11, "alphaFace")]);
    let local = entries(&output, 10);
    assert_eq!(local.len(), 1);
    let entry = &local[0];
    assert_eq!(entry["kind"], 13);
    assert_eq!(entry["containerName"], "resetAlpha");
    assert_eq!(entry["location"]["uri"], ALPHA_URI);
    let ((line, character), (end_line, end_character)) = token_range(ALPHA_SRC, "alphaLocal", 0);
    assert_eq!(
        entry["location"]["range"],
        json!({
            "start": {"line": line, "character": character},
            "end": {"line": end_line, "character": end_character},
        }),
        "flat location range is the name token (selection range)"
    );
    assert!(entry.get("children").is_none() && entry.get("detail").is_none());
    let face = entries(&output, 11);
    assert_eq!(face.len(), 1);
    assert_eq!(face[0]["containerName"], "NamedAlpha");
    assert_eq!(face[0]["kind"], 6);
}

#[test]
fn malformed_params_answer_null() {
    let output = session(&[
        ws_request(10, &json!({})),
        ws_request(11, &json!({"query": 42})),
        ws_request(12, &json!(null)),
    ]);
    for id in [10, 11, 12] {
        assert!(
            result_for(&output, id).expect("result present").is_null(),
            "id {id} must answer null"
        );
    }
}

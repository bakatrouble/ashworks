//! `<fx:Script>`/`<mx:Script>` fragment diagnostics in MXML
//! documents: parse errors inside script bodies mapped back
//! to MXML positions, merged with the MXML parse diagnostics.

use serde_json::Value;

use crate::harness::{
    did_open, last_diagnostics, opening, position_at, range_of, run_messages, shutdown_exit,
};

const URI: &str = "file:///w/App.mxml";

const BROKEN_DOC: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n",
    "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n",
    "    <fx:Script>\n",
    "        public function broken(:void {}\n",
    "    </fx:Script>\n",
    "    <s:Button id=\"b\"/>\n",
    "</s:Application>\n",
);

/// Diagnostics published for one opened MXML document.
fn diagnostics_for(text: &str) -> Vec<Value> {
    let mut messages = opening();
    messages.push(did_open(URI, "mxml", text, 1));
    messages.extend(shutdown_exit());
    let (code, output) = run_messages(&messages);
    assert_eq!(code, 0, "clean shutdown: {output:?}");
    last_diagnostics(&output, URI)
}

/// Expected diagnostic start: `within` bytes into the first
/// occurrence of `needle` in `src` (UTF-16 line/character).
fn start_at(src: &str, needle: &str, within: usize) -> (i64, i64) {
    let at = src.find(needle).expect("needle exists");
    position_at(src, at + within)
}

fn assert_sorted_unique(diags: &[Value]) {
    /// `(start line/char, severity, message, code, end line/char)` sort key.
    type DiagKey = (i64, i64, i64, String, Option<String>, i64, i64);
    let keys: Vec<DiagKey> = diags
        .iter()
        .map(|diag| {
            let ((line, character), (end_line, end_character)) = range_of(diag);
            (
                line,
                character,
                diag["severity"].as_i64().expect("severity"),
                diag["message"].as_str().expect("message").to_string(),
                diag.get("code").and_then(Value::as_str).map(str::to_string),
                end_line,
                end_character,
            )
        })
        .collect();
    for pair in keys.windows(2) {
        assert!(pair[0] < pair[1], "sorted and deduplicated: {keys:?}");
    }
}

#[test]
fn script_syntax_error_maps_to_mxml_position() {
    let diags = diagnostics_for(BROKEN_DOC);
    assert_eq!(diags.len(), 2, "both fragment errors publish: {diags:?}");
    let (first_start, _) = range_of(&diags[0]);
    assert_eq!(
        first_start,
        start_at(BROKEN_DOC, "broken(:", 7),
        "first error at the `:` where an identifier was expected before it"
    );
    assert!(
        diags[0]["message"]
            .as_str()
            .expect("message")
            .contains("expecting identifier")
    );
    let (second_start, _) = range_of(&diags[1]);
    assert_eq!(second_start, start_at(BROKEN_DOC, "broken(:void {", 13));
    assert!(
        diags[1]["message"]
            .as_str()
            .expect("message")
            .contains("expecting rightparen")
    );
    for diag in &diags {
        assert_eq!(diag["severity"], 1);
        assert!(
            diag.get("code").is_none(),
            "uncoded ASC errors carry no code: {diag:?}"
        );
    }
    assert_sorted_unique(&diags);
}

#[test]
fn cdata_script_body_diagnostics_map_too() {
    let doc = concat!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n",
        "    <fx:Script><![CDATA[\n",
        "        public function broken(:void {}\n",
        "    ]]></fx:Script>\n",
        "</s:Application>\n",
    );
    let diags = diagnostics_for(doc);
    assert_eq!(diags.len(), 2, "CDATA body errors publish: {diags:?}");
    let (start, _) = range_of(&diags[0]);
    assert_eq!(
        start,
        start_at(doc, "broken(:", 7),
        "offset lands past the CDATA opener"
    );
    assert_eq!(start.0, 2, "the script line inside the CDATA block");
}

#[test]
fn multiple_script_blocks_both_report() {
    let doc = concat!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n",
        "    <fx:Script>\n",
        "        public function first(:void {}\n",
        "    </fx:Script>\n",
        "    <fx:Script>\n",
        "        var second: int = ;\n",
        "    </fx:Script>\n",
        "</s:Application>\n",
    );
    let diags = diagnostics_for(doc);
    assert_eq!(
        diags.len(),
        3,
        "two errors from block one, one from block two: {diags:?}"
    );
    let (third_start, _) = range_of(&diags[2]);
    assert_eq!(third_start, start_at(doc, "var second: int = ;", 18));
    assert!(
        diags[2]["message"]
            .as_str()
            .expect("message")
            .contains("expecting identifier")
    );
    assert_sorted_unique(&diags);
}

#[test]
fn mx_script_body_also_reports_fragment_errors() {
    let doc = concat!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n",
        "    <mx:Script>\n",
        "        public function broken(:void {}\n",
        "    </mx:Script>\n",
        "</s:Application>\n",
    );
    let diags = diagnostics_for(doc);
    let script_diags: Vec<&Value> = diags
        .iter()
        .filter(|diag| {
            diag["message"]
                .as_str()
                .is_some_and(|message| message.contains("expecting identifier"))
        })
        .collect();
    assert_eq!(
        script_diags.len(),
        1,
        "the mx:Script fragment error surfaces: {diags:?}"
    );
    let (start, _) = range_of(script_diags[0]);
    assert_eq!(start, start_at(doc, "broken(:", 7));
    assert_sorted_unique(&diags);
}

#[test]
fn clean_and_external_scripts_produce_no_diagnostics() {
    let doc = concat!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n",
        "    <fx:Script source=\"ext.as\">public function broken(:void {}</fx:Script>\n",
        "    <fx:Script>\n",
        "        public var count: int = 0;\n",
        "        public function inc():void { count++; }\n",
        "    </fx:Script>\n",
        "</s:Application>\n",
    );
    assert!(
        diagnostics_for(doc).is_empty(),
        "external source= bodies are out of scope; the inline body is clean"
    );
}

#[test]
fn mxml_parse_error_still_surfaces_with_script_diagnostics() {
    let doc = concat!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">\n",
        "    <fx:Script>\n",
        "        public function broken(:void {}\n",
        "    </fx:Script>\n",
        "    <s:Button id=\"b\"></s:Wrong>\n",
        "</s:Application>\n",
    );
    let diags = diagnostics_for(doc);
    assert_eq!(
        diags.len(),
        3,
        "two script errors plus the MXML mismatch: {diags:?}"
    );
    let messages: Vec<&str> = diags
        .iter()
        .map(|diag| diag["message"].as_str().expect("message"))
        .collect();
    assert!(
        messages
            .iter()
            .any(|message| message.contains("matching end-tag")),
        "the MXML parse diagnostic surfaces alongside script ones: {messages:?}"
    );
    assert_sorted_unique(&diags);
    // The script diagnostics precede the mismatch in document order.
    let (mismatch_index, _) = diags
        .iter()
        .enumerate()
        .find(|(_, diag)| {
            diag["message"]
                .as_str()
                .is_some_and(|m| m.contains("matching end-tag"))
        })
        .expect("mismatch diagnostic");
    assert_eq!(mismatch_index, 2);
}

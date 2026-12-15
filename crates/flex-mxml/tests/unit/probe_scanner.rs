//! Java `MxmlScanner` (`flex2/compiler/mxml/dom/MxmlScanner.java`)
//! SAX-to-token semantics plus the generated `ParseException`
//! (`Grammar.jj`, JavaCC template) remapping in `InterfaceCompiler`,
//! exercised through the public `parse` API.
//!
//! - CDATA sections and character data: `characters()`
//!   (`MxmlScanner.java:755-832`) keeps non-whitespace text verbatim
//!   (the trim only gates the whitespace skip) and appends runs to
//!   the previous CDATA token; `CDATANode`/`ScriptNode.getText`
//!   surface the merged text (`ScriptNode.java:60-65`).
//! - Whitespace-only runs are skipped unless the parent preserves
//!   whitespace (`MxmlScanner.java:786-805`); `s:Label` is not one of
//!   the `SPARK_TEXT_TAGS` (`StandardDefs.java:456-475`), so its
//!   whitespace-only text is dropped like inter-element whitespace.
//! - `<!--` comments are ignored on the stock path
//!   (`processComments=false` ⇒ `CDATAHandler.comment` returns early,
//!   `MxmlScanner.java:904-910`).
//! - Grammar failures surface through `InterfaceCompiler.parseMXML`'s
//!   remap (`InterfaceCompiler.java:556-583`): the generated
//!   `ParseException.getMessage` text (token images passed through
//!   `add_escapes`, which backslash-escapes newline/tab/quotes/
//!   backslash and low controls so the `Encountered "…"` regex matches
//!   on one line) is discarded and replaced by the localized
//!   `InvalidToken(parent, child)` built from the *raw* token images.

use flex_mxml::{Node, parse};

const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";
const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";

fn app(inner: &str) -> String {
    format!("<s:Application {SPARK} {FX} {MX}>{inner}</s:Application>")
}

/// Text of the first `fx:Script` child of the root.
#[allow(
    clippy::expect_used,
    reason = "test helper: synthetic documents must parse with a script child"
)]
fn script_text(source: &str) -> String {
    let doc = parse(source).expect("document must parse");
    let Node::Application { children, .. } = &doc.root else {
        panic!("application root expected");
    };
    children
        .iter()
        .find_map(|child| match child {
            Node::Script { text, .. } => Some(text.clone()),
            _ => None,
        })
        .expect("script child expected")
}

#[test]
fn cdata_section_is_verbatim_script_text() {
    // CDATA content with `&` and `<` reaches the Script text intact
    // (CDATAHandler inCDATA → characters → CDATANode, then
    // `ScriptNode.getText` over the CDATA child).
    let text = script_text(&app("<fx:Script><![CDATA[body & < text]]></fx:Script>"));
    assert_eq!(text, "body & < text");
}

#[test]
fn script_text_merges_text_cdata_and_entity_runs() {
    // Consecutive character runs append into one CDATA token
    // (`characters` append arm, `MxmlScanner.java:763-823`), so
    // plain text, a CDATA section, and an entity reference read as
    // one continuous script body.
    let text = script_text(&app("<fx:Script>aa<![CDATA[bb]]>cc&amp;dd</fx:Script>"));
    assert_eq!(text, "aabbcc&dd");
    // Plain (non-CDATA) bodies are likewise verbatim, newlines kept.
    let text = script_text(&app("<fx:Script>\nvar x = 1;\n</fx:Script>"));
    assert_eq!(text, "\nvar x = 1;\n");
}

#[test]
fn whitespace_between_elements_is_dropped() {
    // Whitespace-only character data between elements is skipped
    // when the parent does not preserve whitespace (the
    // `kind != CDATA && trim().isEmpty()` skip arm,
    // `MxmlScanner.java:786-805`).
    let doc = parse(&app(
        "<s:Button id=\"b\">   <s:Label text=\"x\"/>   </s:Button>",
    ))
    .expect("document must parse");
    let Node::Application { children, .. } = &doc.root else {
        panic!("application root expected");
    };
    let Node::Component { children, .. } = &children[0] else {
        panic!("button component expected");
    };
    assert_eq!(children.len(), 1, "only the Label remains: {children:?}");
    assert!(matches!(&children[0], Node::Component { .. }));
}

#[test]
fn whitespace_only_label_text_is_dropped() {
    // `s:Label` is not in `SPARK_TEXT_TAGS` (the SDK-22601 preserve
    // set, `StandardDefs.java:456-475`), so whitespace-only text
    // under it skips exactly like inter-element whitespace.
    let doc = parse(&app("<s:Label>   </s:Label>")).expect("document must parse");
    let Node::Application { children, .. } = &doc.root else {
        panic!("application root expected");
    };
    let Node::Component { children, .. } = &children[0] else {
        panic!("label component expected");
    };
    assert!(children.is_empty(), "ws-only text dropped: {children:?}");
}

#[test]
fn spaced_text_keeps_its_spaces() {
    // The skip gate trims only to *test* emptiness; kept character
    // data is the raw image (`MxmlScanner.java:758,786-813`), so
    // surrounding and interior spaces survive untouched.
    let doc = parse(&app("<s:Label>  spaced  text  </s:Label>")).expect("document must parse");
    let Node::Application { children, .. } = &doc.root else {
        panic!("application root expected");
    };
    let Node::Component { children, .. } = &children[0] else {
        panic!("label component expected");
    };
    assert_eq!(children.len(), 1, "{children:?}");
    assert!(matches!(&children[0], Node::Text(t) if t == "  spaced  text  "));
}

#[test]
fn three_dash_comment_is_ignored_without_asdoc_processing() {
    // Stock `processComments=false`: `CDATAHandler.comment` returns
    // before storing anything (`MxmlScanner.java:904-910`), so a
    // `<!--- … --->` block neither errors nor attaches to the next
    // element.
    let doc = parse(&app(
        "<!---/**\n- first item\n- @private \n- last item\n*/--><s:Button id=\"b\"/>",
    ))
    .expect("document must parse");
    let dump = doc.dump();
    assert!(dump.contains("s:Button"), "{dump}");
    assert!(!dump.contains("first item"), "{dump}");
}

#[test]
fn invalid_token_uses_raw_token_images() {
    // `add_escapes` exists only to make the `Encountered "…"` regex
    // gate match (`InterfaceCompiler.java:560-579`); the localized
    // `InvalidToken(parent, child)` is then built from the raw
    // token images, so quotes, backslashes, tabs, and newlines in
    // the offending text appear unescaped in the message.
    let err = parse(&app("<fx:Declarations>a\"b\\c\td\ne</fx:Declarations>")).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Parse error: 'a\"b\\c\td\ne' is not allowed to follow '<fx:Declarations>'."
    );
}

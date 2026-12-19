//! Trivia-retention audit for FLEX-21 slice 1 (see
//! `docs/workflow/formatter-linter.md`).
//!
//! These tests pin the *current* MXML DOM behaviour as evidence: the
//! DOM is not lossless (comments and PIs are dropped or reduced to
//! payload strings, whitespace-only text vanishes, entities are
//! decoded, quote style and self-closing form are not recorded), so
//! slice 1 does not format MXML. Text that survives (notably CDATA
//! script bodies) is kept verbatim.

use flex_mxml::{Attribute, Node, parse};

const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";
const FX: &str = "xmlns:fx=\"http://ns.adobe.com/mxml/2009\"";

#[expect(
    clippy::expect_used,
    reason = "test helper: fail loudly on a sample that must parse"
)]
fn app_children(src: &str) -> Vec<Node> {
    let doc = parse(src).expect("audit sample parses");
    match doc.root {
        Node::Application { children, .. } | Node::Component { children, .. } => children,
        other => panic!("root is not a component: {other:?}"),
    }
}

#[test]
fn comments_are_validated_then_dropped() {
    let src = format!("<s:Application {SPARK}><!-- SECRET_COMMENT --><s:Button/></s:Application>");
    let doc = parse(&src).expect("audit sample parses");
    assert!(!doc.dump().contains("SECRET_COMMENT"), "{}", doc.dump());
    assert_eq!(app_children(&src).len(), 1);
    // A `--` inside the body is still a hard parse error (validated
    // before the comment is dropped).
    let bad = format!("<s:Application {SPARK}><!-- a -- b --></s:Application>");
    assert!(parse(&bad).is_err(), "comment with -- must error");
}

#[test]
fn processing_instructions_keep_only_a_trimmed_payload() {
    let src = format!("<s:Application {SPARK}><?foo   bar baz?><s:Button/></s:Application>");
    let doc = parse(&src).expect("audit sample parses");
    // Only the data payload survives (in document order): the target
    // name (`foo`), its position, and surrounding whitespace are not
    // recorded, and no DOM node is produced for the PI.
    assert_eq!(doc.pi_warnings, ["bar baz"]);
    assert_eq!(app_children(&src).len(), 1);
}

#[test]
fn xml_declaration_is_dropped() {
    let bare = format!("<s:Application {SPARK}><s:Button/></s:Application>");
    let with_decl = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>{bare}");
    let (bare_doc, decl_doc) = (
        parse(&bare).expect("audit sample parses"),
        parse(&with_decl).expect("audit sample parses"),
    );
    // No PI warning and no node for the declaration; the documents
    // agree once tag line/column numbers (shifted by the decl's
    // bytes) are erased from the dump.
    assert!(bare_doc.pi_warnings.is_empty() && decl_doc.pi_warnings.is_empty());
    let strip_positions = |dump: &str| {
        dump.chars()
            .filter(|c| !c.is_ascii_digit())
            .collect::<String>()
    };
    assert_eq!(
        strip_positions(&bare_doc.dump()),
        strip_positions(&decl_doc.dump())
    );
}

#[test]
fn whitespace_only_text_between_elements_is_dropped() {
    let src = format!("<s:Application {SPARK}>\n   \n<s:Button/>\n</s:Application>");
    let children = app_children(&src);
    assert_eq!(children.len(), 1, "{children:?}");
    assert!(matches!(children[0], Node::Component { .. }));
}

#[test]
fn text_is_entity_decoded_and_cdata_whitespace_only_is_dropped() {
    let labelled =
        format!("<s:Application {SPARK}><s:Label>Fish &amp; Chips</s:Label></s:Application>");
    let dump = parse(&labelled).expect("audit sample parses").dump();
    assert!(dump.contains("Fish & Chips"), "{dump}");
    assert!(!dump.contains("&amp;"), "{dump}");

    let blank_cdata =
        format!("<s:Application {SPARK}><s:Label><![CDATA[   ]]></s:Label></s:Application>");
    let children = app_children(&blank_cdata);
    match &children[0] {
        Node::Component { children, .. } => {
            assert!(children.is_empty(), "whitespace CDATA kept: {children:?}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn cdata_script_bodies_are_kept_verbatim() {
    let body = "// SECRET_IN_SCRIPT\n\nvar x:int = 1;  \n";
    let src = format!(
        "<s:Application {SPARK} {FX}><fx:Script><![CDATA[{body}]]></fx:Script></s:Application>"
    );
    let children = app_children(&src);
    match &children[0] {
        Node::Script { text, .. } => assert_eq!(text, body),
        other => panic!("{other:?}"),
    }
}

#[test]
fn attributes_are_decoded_quote_normalized_and_xmlns_consumed() {
    let single =
        format!("<s:Application {SPARK}><s:Button label='a &amp; b' width=\"3\"/></s:Application>");
    let doubleq =
        format!("<s:Application {SPARK}><s:Button label=\"a &amp; b\" width='3'/></s:Application>");
    // Quote style is not recorded: the two documents are identical.
    assert_eq!(
        parse(&single).expect("audit sample parses"),
        parse(&doubleq).expect("audit sample parses")
    );
    let children = app_children(&single);
    match &children[0] {
        Node::Component {
            attributes, tag, ..
        } => {
            assert_eq!(
                attributes,
                &vec![
                    Attribute {
                        name: "label".to_string(),
                        value: "a & b".to_string()
                    },
                    Attribute {
                        name: "width".to_string(),
                        value: "3".to_string()
                    },
                ]
            );
            // xmlns declarations never appear as attributes.
            assert!(attributes.iter().all(|a| !a.name.starts_with("xmlns")));
            assert_eq!(tag.qualified(), "s:Button");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn self_closing_and_paired_empty_elements_are_indistinguishable() {
    let empty = format!("<s:Application {SPARK}><s:Button/></s:Application>");
    let paired = format!("<s:Application {SPARK}><s:Button></s:Button></s:Application>");
    assert_eq!(
        parse(&empty).expect("audit sample parses"),
        parse(&paired).expect("audit sample parses")
    );
}

#[test]
fn tags_keep_line_and_column_but_no_byte_offset() {
    let near = format!("<s:Application {SPARK}>\n<s:Button/>\n</s:Application>");
    let far = format!("<s:Application {SPARK}>\n\n\n<s:Button/>\n</s:Application>");
    let line_of = |src: &str| match &app_children(src)[0] {
        Node::Component { tag, .. } => tag.line,
        other => panic!("{other:?}"),
    };
    assert_eq!(line_of(&near), 2);
    assert_eq!(line_of(&far), 4);
    // `Tag` has no offset/length fields (see `dom/mod.rs`): the source
    // slice of an element cannot be recovered from the DOM.
}

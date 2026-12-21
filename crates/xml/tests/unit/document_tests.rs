//! Standalone document parsing: prolog/epilog, declarations,
//! positions, entity-only decoding, and fragment contents.

use ash_ast::xml::{XmlName, XmlNode};
use ash_xml::{parse_document, parse_fragment};

#[test]
fn declaration_and_prolog_become_top_level_nodes() {
    let src = "<?xml version=\"1.0\"?>\n<!DOCTYPE greeting [ <!ENTITY x \"a>b\"> ]>\n<!-- c -->\n<a>hi &amp; bye</a>\n";
    let doc = parse_document(src).expect("parse");
    let XmlNode::Fragment(root) = &doc.root else {
        panic!("fragment root for multi-node document");
    };
    // pi, text, decl, text, comment, text, element, text
    assert_eq!(root.children.len(), 8);
    assert!(matches!(root.children[0], XmlNode::Pi { .. }));
    let XmlNode::Decl { text, .. } = &root.children[2] else {
        panic!("decl node");
    };
    assert_eq!(text, "DOCTYPE greeting [ <!ENTITY x \"a>b\"> ]");
    assert!(matches!(root.children[4], XmlNode::Comment { .. }));
    let XmlNode::Element(el) = &root.children[6] else {
        panic!("root element");
    };
    let XmlNode::Text { decoded, span } = &el.children[0] else {
        panic!("text");
    };
    assert_eq!(decoded, "hi & bye");
    assert_eq!(&src[span.start..span.end], "hi &amp; bye");
    assert_eq!(span.line, 4);
}

#[test]
fn single_element_document_keeps_element_root() {
    let doc = parse_document("<a x=\"1\">t</a>").expect("parse");
    let XmlNode::Element(el) = &doc.root else {
        panic!("element root");
    };
    assert!(!el.recovered);
    assert_eq!(doc.span.start, 0);
    assert_eq!(doc.span.end, "<a x=\"1\">t</a>".len());
    match &el.attrs[0].value {
        Some(ash_ast::xml::XmlAttrValue::Quoted { decoded, quote }) => {
            assert_eq!(decoded, "1");
            assert_eq!(*quote, '"');
        }
        other => panic!("attr value: {other:?}"),
    }
}

#[test]
fn braces_are_plain_text_and_backslash_u_stays_literal() {
    let doc = parse_document("<a>{not a hole} \\u0041</a>").expect("parse");
    let XmlNode::Element(el) = &doc.root else {
        panic!("element");
    };
    assert_eq!(doc.holes().count(), 0);
    let XmlNode::Text { decoded, .. } = &el.children[0] else {
        panic!("text");
    };
    assert_eq!(decoded, "{not a hole} \\u0041");
}

#[test]
fn cdata_comment_and_pi_children() {
    let doc = parse_document("<a><![CDATA[x < y & z]]><!--n--><?pi data?></a>").expect("parse");
    let XmlNode::Element(el) = &doc.root else {
        panic!("element");
    };
    assert!(matches!(&el.children[0], XmlNode::CData { text, .. } if text == "x < y & z"));
    assert!(matches!(&el.children[1], XmlNode::Comment { text, .. } if text == "n"));
    assert!(matches!(&el.children[2], XmlNode::Pi { text, .. } if text == "pi data"));
}

#[test]
fn fragment_parsing_collects_mixed_content() {
    let nodes = parse_fragment("t <b>x</b> &lt;").expect("parse");
    assert_eq!(nodes.len(), 3);
    assert!(matches!(&nodes[0], XmlNode::Text { decoded, .. } if decoded == "t "));
    assert!(matches!(&nodes[1], XmlNode::Element(_)));
    assert!(matches!(&nodes[2], XmlNode::Text { decoded, .. } if decoded == " <"));
}

#[test]
fn stray_close_tag_is_an_error() {
    let err = parse_document("<a>x</a></b>").expect_err("stray close");
    assert_eq!(err.to_string(), "Syntax error.");
}

#[test]
fn empty_and_text_documents() {
    let doc = parse_document("").expect("parse");
    assert!(matches!(doc.root, XmlNode::Fragment(ref f) if f.children.is_empty()));
    let doc = parse_document("plain").expect("parse");
    assert!(matches!(&doc.root, XmlNode::Text { decoded, .. } if decoded == "plain"));
}

#[test]
fn names_split_prefix_at_first_colon() {
    let doc = parse_document("<ns:a xmlns:ns=\"u\"/>").expect("parse");
    let XmlNode::Element(el) = &doc.root else {
        panic!("element");
    };
    match &el.name {
        XmlName::Named(q) => {
            assert_eq!(q.prefix.as_deref(), Some("ns"));
            assert_eq!(q.local, "a");
        }
        other => panic!("name: {other:?}"),
    }
}

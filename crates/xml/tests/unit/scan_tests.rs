//! E4X probe behavior through the extracted scanner: holes,
//! entity/`\uXXXX` decoding, mismatched/unclosed recovery, and
//! the `<!…>` rejection in E4X mode.

use ash_ast::xml::{XmlName, XmlNode};
use ash_xml::{XmlProbe, decode_xml_entities, decode_xml_text, scan_xml, scan_xml_with_holes};

fn probe(src: &str) -> ash_ast::xml::XmlDoc<ash_xml::XmlCode> {
    match scan_xml(src, 0).expect("scan") {
        XmlProbe::Xml { doc, .. } => doc,
        XmlProbe::NotXml => panic!("expected XML literal"),
    }
}

#[test]
fn holes_carry_source_and_position() {
    let doc = probe("<a b={v}>x {w} y</a>");
    let holes: Vec<_> = doc.holes().collect();
    assert_eq!(holes.len(), 2);
    assert_eq!(holes[0].text, "v");
    assert_eq!(holes[1].text, "w");
    assert_eq!(holes[1].offset, 12);
}

#[test]
fn hole_mapping_applies_in_document_order() {
    let seen = std::cell::RefCell::new(Vec::new());
    let mapped = scan_xml_with_holes("<a>{x}{y}</a>", 0, &mut |code| {
        seen.borrow_mut().push(code.text.clone());
        code.text.to_uppercase()
    })
    .expect("scan");
    let XmlProbe::Xml { doc, .. } = mapped else {
        panic!("expected XML literal");
    };
    assert_eq!(*seen.borrow(), vec!["x".to_string(), "y".to_string()]);
    let holes: Vec<_> = doc.holes().map(String::as_str).collect();
    assert_eq!(holes, vec!["X", "Y"]);
}

#[test]
fn entities_and_unicode_escapes_decode_in_e4x_mode() {
    assert_eq!(decode_xml_text("&lt;a&gt; &amp; &#65; &#x42;"), "<a> & A B");
    assert_eq!(decode_xml_text("XX\\u0041YY"), "XXAYY");
    assert_eq!(decode_xml_entities("XX\\u0041YY"), "XX\\u0041YY");
    assert_eq!(decode_xml_entities("&unknown; &"), "&unknown; &");
    let doc = probe("<a>&#123;hi&#125;</a>");
    let XmlNode::Element(el) = &doc.root else {
        panic!("element");
    };
    assert_eq!(el.children.len(), 1);
    let XmlNode::Text { decoded, .. } = &el.children[0] else {
        panic!("text");
    };
    assert_eq!(decoded, "{hi}");
}

#[test]
fn mismatched_and_unclosed_elements_are_recovered_not_rejected() {
    // The `</a>` closes the inner `<b>` by shape (any name closes),
    // leaving `<a>` unclosed at EOS: both are recovered.
    let doc = probe("<a><b>x</a>");
    let XmlNode::Element(el) = &doc.root else {
        panic!("element");
    };
    assert!(el.recovered);
    assert!(el.close_name.is_none());
    let XmlNode::Element(inner) = &el.children[0] else {
        panic!("inner element");
    };
    assert!(inner.recovered);
    match &inner.close_name {
        Some(XmlName::Named(q)) => assert_eq!(q.local, "a"),
        other => panic!("close name: {other:?}"),
    }

    let unclosed = probe("<a>x");
    let XmlNode::Element(el) = &unclosed.root else {
        panic!("element");
    };
    assert!(el.recovered);
    assert!(el.close_name.is_none());
}

#[test]
fn fragments_and_operator_fallback() {
    let doc = probe("<>a {v}</>");
    assert!(matches!(doc.root, XmlNode::Fragment(_)));
    assert_eq!(scan_xml("a <= b", 2).expect("scan"), XmlProbe::NotXml);
    assert_eq!(scan_xml("x", 0).expect("scan"), XmlProbe::NotXml);
}

#[test]
fn decl_is_rejected_in_e4x_mode() {
    let err = scan_xml("<!DOCTYPE greeting>", 0).expect_err("decl rejected");
    assert_eq!(err.to_string(), "Syntax error.");
    let err = scan_xml("<a><!DOCTYPE greeting></a>", 0).expect_err("decl rejected");
    assert_eq!(err.to_string(), "Syntax error.");
}

#[test]
fn errors_carry_typed_variants() {
    use ash_xml::XmlScanError;
    assert!(matches!(
        scan_xml("<a", 0),
        Err(XmlScanError::UnterminatedLiteral { .. })
    ));
    assert!(matches!(
        scan_xml("<a>{x</a>", 0),
        Err(XmlScanError::UnterminatedEmbedded { .. })
    ));
    assert!(matches!(
        scan_xml("<!-- never closed", 0),
        Err(XmlScanError::Syntax { .. })
    ));
}

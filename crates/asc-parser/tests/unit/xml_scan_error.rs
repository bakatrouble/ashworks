//! `XmlScanError` Display text is the lexer diagnostic surface, so
//! the typed enum must render the historic scanner messages
//! verbatim, and `scan_xml` must classify failures by variant.

use ash_asc_parser::lexer::{XmlScanError, scan_xml};

#[test]
fn xml_scan_error_display_text_is_unchanged() {
    let cases: Vec<(XmlScanError, &str)> = vec![
        (XmlScanError::Syntax { at: 1 }, "Syntax error."),
        (XmlScanError::InvalidName { at: 1 }, "invalid xml name"),
        (
            XmlScanError::UnterminatedLiteral { at: 1 },
            "unterminated XML literal",
        ),
        (
            XmlScanError::ExpectedAttributeName { at: 1 },
            "expected attribute name or `>` in XML tag",
        ),
        (
            XmlScanError::ExpectedAttributeValue { at: 1 },
            "expected string or `{expression}` for XML attribute value",
        ),
        (
            XmlScanError::ExpectedCloseTagName { at: 1 },
            "expected tag name in XML close tag",
        ),
        (
            XmlScanError::ExpectedCloseTagEnd { at: 1 },
            "expected `>` to close XML tag",
        ),
        (
            XmlScanError::NestingTooDeep { at: 1 },
            "XML literal nesting too deep",
        ),
        (
            XmlScanError::UnterminatedEmbedded { at: 1 },
            "unterminated `{…}` in XML literal",
        ),
        (
            XmlScanError::EmbeddedNestingTooDeep { at: 1 },
            "embedded expression nesting too deep",
        ),
        (
            XmlScanError::UnterminatedQuoted { at: 1 },
            "unterminated string in XML tag",
        ),
    ];
    for (err, expected) in cases {
        assert_eq!(err.to_string(), expected);
    }
}

#[test]
fn scan_xml_failures_carry_typed_variants() {
    // Unterminated top-level markup section: the plain syntax error.
    assert_eq!(
        scan_xml("<!-- never closed", 0),
        Err(XmlScanError::Syntax { at: 0 })
    );
    // `<a` then EOF inside the open tag.
    assert_eq!(
        scan_xml("<a", 0),
        Err(XmlScanError::UnterminatedLiteral { at: 2 })
    );
    // Unterminated embedded expression in content.
    assert_eq!(
        scan_xml("<a>{x</a>", 0),
        Err(XmlScanError::UnterminatedEmbedded { at: 3 })
    );
}

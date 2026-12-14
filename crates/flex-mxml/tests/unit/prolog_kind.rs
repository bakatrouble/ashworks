//! The Xerces prolog rejection is carried as a structured `ParseError`
//! variant, never inferred by matching its rendered message.

use flex_mxml::parser::{ParseError, parse, parse_all};

/// Both entry points emit the dedicated variant, so the compiler core can
/// select the positioned `1:1` recovery block without a substring match.
#[test]
fn prolog_rejection_is_a_structured_variant() {
    let source = "junk<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>";
    assert_eq!(parse(source), Err(ParseError::PrologContent));
    assert_eq!(parse_all(source), Err(vec![ParseError::PrologContent]));
}

/// The variant's `Display` is byte-identical to the old `Xml(String)`
/// rendering, so every other diagnostic path stays unchanged.
#[test]
fn prolog_variant_keeps_reference_display() {
    assert_eq!(
        ParseError::PrologContent.to_string(),
        "XML error: content is not allowed in prolog"
    );
    assert_ne!(
        ParseError::PrologContent,
        ParseError::Xml("content is not allowed in prolog".to_string())
    );
}

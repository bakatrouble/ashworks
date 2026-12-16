//! Java `FXGException` (`com.adobe.fxg.FXGException`,
//! `modules/fxgutils/src/java/com/adobe/fxg/FXGException.java`)
//! position/message semantics, exercised through `validate_fxg`.
//!
//! Java throw sites construct the exception with the SAX locator
//! position and a bundle key plus arguments
//! (`new FXGException(startLine, startColumn, "UnknownElementInVersion",
//! version, localName)`, `FXGSAXScanner.java:199`); `getMessage()`
//! resolves the key through the exception resource bundle and applies
//! `MessageFormat` substitution of the arguments
//! (`FXGException.java:171-231`, `FXGLocalizationUtil.java:121-126`), so
//! the user-visible text is the resolved message alone — the line and
//! column travel as separate accessors (`getLineNumber`/
//! `getColumnNumber`, `FXGException.java:190-203`). The Rust
//! `FxgError` is the counterpart record: `message` is the already
//! resolved text (the bundle's `''{1}''` quoting due to literal
//! quotes, `FXGException_en.properties:87`) and `line`/`col` are the
//! same 1-based locator fields. The eight-constructor API, cause
//! chain, locale overload, and `-1` defaults have no Rust equivalent
//! (recorded in `docs/workflow/probe-adaptation.md`).

use flex_media::fxg::validate_fxg;

const NS: &str = "http://ns.adobe.com/fxg/2008";

#[test]
fn error_display_is_the_message_and_position_is_separate() {
    // Unknown attribute on the second line: the resolved message is
    // the whole display text (no position prefix — `FXGException.
    // getMessage` returns the localized, substituted string only),
    // and the position is the locator just past the start tag.
    let doc = format!(
        "<Graphic xmlns=\"{NS}\" version=\"2.0\" viewWidth=\"100\" viewHeight=\"100\">\n\
         <Rect bogus=\"1\"/>\n</Graphic>"
    );
    let err = validate_fxg(doc.as_bytes()).expect_err("bogus attribute must fail");
    assert_eq!((err.line, err.col), (2, 18));
    assert_eq!(
        err.message,
        "Attribute 'bogus' not supported by node 'Rect'."
    );
    assert_eq!(err.to_string(), err.message);
}

#[test]
fn unknown_element_error_tracks_the_line_past_the_first() {
    // `UnknownElementInVersion` bundle text
    // `Element name ''{1}'' is unknown in FXG Version ''{0}''.`
    // (`FXGException_en.properties:87`) resolves with MessageFormat
    // quote-doubling to literal quotes around the substituted name
    // and version; the exception carries the element's line (3) and
    // the column just past its empty-element tag.
    let doc = format!(
        "<Graphic xmlns=\"{NS}\" version=\"2.0\"\n viewWidth=\"100\" viewHeight=\"100\">\n\
         <Widget/>\n</Graphic>"
    );
    let err = validate_fxg(doc.as_bytes()).expect_err("unknown element must fail");
    assert_eq!((err.line, err.col), (3, 10));
    assert_eq!(
        err.message,
        "Element name 'Widget' is unknown in FXG Version '2.0'."
    );
}

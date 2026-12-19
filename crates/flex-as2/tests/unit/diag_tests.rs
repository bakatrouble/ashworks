//! Diagnostics: line/col derivation and repo-grammar text headers.

use flex_as2::diag::{Diagnostic, Severity, line_col};
use flex_as2::span::{FileId, Span};

#[test]
fn line_col_lf() {
    assert_eq!(line_col("abc\ndef\nghi", 0), (1, 1));
    assert_eq!(line_col("abc\ndef\nghi", 4), (2, 1));
    assert_eq!(line_col("abc\ndef\nghi", 6), (2, 3));
    assert_eq!(line_col("abc\ndef\nghi", 8), (3, 1));
}

#[test]
fn line_col_crlf_counts_once() {
    assert_eq!(line_col("ab\r\ncd", 3), (1, 3));
    assert_eq!(line_col("ab\r\ncd", 4), (2, 1));
    assert_eq!(line_col("ab\rcd", 3), (2, 1));
}

#[test]
fn render_text_uses_repo_header_grammar() {
    let src = "var x = ;\n";
    let span = Span::new_unchecked(8, 9, FileId::new(0));
    let diag = Diagnostic::at(
        Some("test.as".to_string()),
        src,
        span,
        Severity::Error,
        "expected expression",
        Some("flex-as2.parse"),
    );
    let text = diag.render_text(Some(src));
    assert!(
        text.starts_with("test.as(1): col: 9 Error: expected expression\n"),
        "unexpected header: {text:?}"
    );
    assert!(text.contains("var x = ;"), "excerpt missing: {text:?}");
    assert!(text.contains('^'), "caret missing: {text:?}");
}

#[test]
fn render_text_bare() {
    let diag = Diagnostic::error("boom");
    assert_eq!(diag.render_text(None), "Error: boom\n");
}

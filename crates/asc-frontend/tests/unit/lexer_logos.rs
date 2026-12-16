//! Extended lexer shape pins for the Logos-based ordinary scanner
//! (FLEX-159): XML/comment/string context scanners, Unicode identifier
//! boundaries, recovery streams, and EOF spans. Sibling of `lexer.rs`,
//! which pins the Logos number/punctuation shapes.

use asc_frontend::lexer::{TokenKind, tokenize};

/// Token kinds with the trailing `Eof` stripped.
fn kinds(src: &str) -> Vec<TokenKind> {
    let mut toks = tokenize(src).unwrap();
    assert!(matches!(toks.pop().map(|t| t.kind), Some(TokenKind::Eof)));
    toks.into_iter().map(|t| t.kind).collect()
}

fn ident(s: &str) -> TokenKind {
    TokenKind::Ident(s.to_string())
}

#[test]
fn xml_shapes_and_relational_lt() {
    let has_xml = |src: &str, is_list: bool| {
        tokenize(src)
            .unwrap()
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Xml { is_list: l, .. } if *l == is_list))
    };
    assert!(has_xml("var x:XML = <a>hi</a>;", false));
    assert!(has_xml("var x:XML = <>hi</>;", true));
    assert!(has_xml("var x:XML = <![CDATA[foo]]>;", false));
    // Relational `<` (and its compounds) never opens an XML literal.
    assert_eq!(kinds("a < b"), vec![ident("a"), TokenKind::Lt, ident("b")]);
    assert_eq!(
        kinds("a << b"),
        vec![ident("a"), TokenKind::Shl, ident("b")]
    );
    assert_eq!(
        kinds("a <= b"),
        vec![ident("a"), TokenKind::LtEq, ident("b")]
    );
    // `<<` in primary position still falls back to the shift operator.
    assert_eq!(
        kinds("var x = <<b>"),
        vec![
            TokenKind::KwVar,
            ident("x"),
            TokenKind::Assign,
            TokenKind::Shl,
            ident("b"),
            TokenKind::Gt
        ]
    );
    // After `.` the `<` is a type-argument open, never XML.
    assert_eq!(
        kinds("x = a.<b>;")[2..5],
        [ident("a"), TokenKind::Dot, TokenKind::Lt]
    );
    // Unterminated CDATA errors bare at the `<`.
    let err = tokenize("<![CDATA[foo").unwrap_err();
    assert_eq!(
        (err.line, err.column, err.message.as_str()),
        (1, 1, "Syntax error.")
    );
}

#[test]
fn comments_are_trivia_with_positions() {
    assert_eq!(kinds("a/**/b"), vec![ident("a"), ident("b")]);
    // Block comments do not nest: the first `*/` closes.
    assert_eq!(kinds("a /* /* */ b"), vec![ident("a"), ident("b")]);
    let toks = tokenize("a // c\nb").unwrap();
    assert!(toks[1].newline_before);
    assert_eq!((toks[1].span.line, toks[1].span.column), (2, 1));
    let toks = tokenize("a /* multi\nline */ b").unwrap();
    assert!(toks[1].newline_before);
    assert_eq!((toks[1].span.line, toks[1].span.column), (2, 9));
    let err = tokenize("a /* unterminated").unwrap_err();
    assert_eq!(err.message, "/* found without matching */ .");
    assert_eq!((err.line, err.column), (1, 3));
}

#[test]
fn strings_continuations_and_errors() {
    let text = |src: &str| {
        tokenize(src)
            .unwrap()
            .into_iter()
            .find_map(|t| match t.kind {
                TokenKind::Str(s) => Some(s),
                _ => None,
            })
            .unwrap()
    };
    // Backslash-newline is a line continuation inside the literal.
    assert_eq!(text("\"line1\\\nline2\""), "line1\nline2");
    assert_eq!(text("'a\\'b'"), "a'b");
    let err = tokenize("\"abc").unwrap_err();
    assert_eq!((err.line, err.column), (1, 1));
    assert_eq!(
        err.message,
        "Syntax error: input ended before reaching the closing quotation mark \
         for a string literal."
    );
    let err = tokenize("\"bad\nnewline\"").unwrap_err();
    assert_eq!((err.line, err.column), (1, 1));
    assert_eq!(
        err.message,
        "Syntax error: A string literal must be terminated before the line break."
    );
    // Backtick is not a string opener in this grammar.
    let err = tokenize("`x`").unwrap_err();
    assert_eq!(
        (err.line, err.column, err.message.as_str()),
        (1, 1, "Syntax error.")
    );
}

#[test]
fn identifiers_keywords_and_unicode_boundaries() {
    assert_eq!(kinds("while"), vec![TokenKind::KwWhile]);
    assert_eq!(kinds("whileg"), vec![ident("whileg")]);
    assert_eq!(kinds("$foo _x$1"), vec![ident("$foo"), ident("_x$1")]);
    assert_eq!(
        kinds("var \u{4e2d}\u{6587} = 1;")[1],
        ident("\u{4e2d}\u{6587}")
    );
    // Multibyte identifiers: span len counts bytes, column counts chars.
    let toks = tokenize("caf\u{e9} x").unwrap();
    assert_eq!(
        (toks[0].span.len, toks[1].span.offset, toks[1].span.column),
        (5, 6, 6)
    );
    // Combining marks and non-ASCII digits are not identifier parts here.
    for src in ["a\u{301}b", "a\u{661}b"] {
        let err = tokenize(src).unwrap_err();
        assert_eq!(
            (err.offset, err.column, err.message.as_str()),
            (1, 2, "Syntax error."),
            "{src}"
        );
    }
    let err = tokenize("\u{fffd}abc").unwrap_err();
    assert_eq!(
        (err.line, err.column, err.message.as_str()),
        (1, 1, "Syntax error.")
    );
}

#[test]
fn error_positions_and_recovery_streams() {
    let (toks, errs) = asc_frontend::lexer::tokenize_all("a # b # c");
    let got: Vec<TokenKind> = toks.iter().map(|t| t.kind.clone()).collect();
    assert_eq!(
        got,
        vec![ident("a"), ident("b"), ident("c"), TokenKind::Eof]
    );
    assert_eq!(
        errs.iter()
            .map(|e| (e.offset, e.line, e.column))
            .collect::<Vec<_>>(),
        vec![(2, 1, 3), (6, 1, 7)]
    );
    // An unterminated string still yields its `Str` token in recovery.
    let (toks, errs) = asc_frontend::lexer::tokenize_all("var s = \"unterminated\nvar t = 2;");
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::Str(s) if s == "unterminated"))
    );
    assert_eq!(errs.len(), 1);
    assert_eq!((errs[0].line, errs[0].column), (1, 9));
    assert_eq!(
        errs[0].code,
        asc_frontend::lexer::tokenize("var s = \"x\n\"")
            .unwrap_err()
            .code
    );
}

#[test]
fn eof_span_quirks() {
    // End of input is always (last line + 1, column 1) without a trailing
    // newline, and the scanner's own line/column after one.
    let eof = |src: &str| {
        let toks = tokenize(src).unwrap();
        let t = toks.last().unwrap();
        assert_eq!(t.kind, TokenKind::Eof);
        (t.span.offset, t.span.line, t.span.column)
    };
    assert_eq!(eof(""), (0, 1, 1));
    assert_eq!(eof("a"), (1, 2, 1));
    assert_eq!(eof("a\n"), (2, 2, 1));
    assert_eq!(eof("a\n\n"), (3, 3, 1));
}

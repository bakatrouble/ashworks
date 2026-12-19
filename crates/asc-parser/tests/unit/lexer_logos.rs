//! Extended lexer shape pins for the Logos-based ordinary scanner
//! (FLEX-159): XML/comment/string context scanners, Unicode identifier
//! boundaries, recovery streams, and EOF spans. Sibling of `lexer.rs`,
//! which pins the Logos number/punctuation shapes.

use asc_parser::lexer::{TokenKind, tokenize};

/// Token kinds with the trailing `Eof` stripped.
fn kinds(src: &str) -> Vec<TokenKind> {
    let mut toks = tokenize(src).unwrap();
    assert!(matches!(toks.pop().map(|t| t.kind), Some(TokenKind::Eof)));
    toks.into_iter().map(|t| t.kind).collect()
}

fn ident(s: &str) -> TokenKind {
    TokenKind::Ident(asc_parser::Symbol::intern(s))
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
    let (toks, errs) = asc_parser::lexer::tokenize_all("a # b # c");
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
    let (toks, errs) = asc_parser::lexer::tokenize_all("var s = \"unterminated\nvar t = 2;");
    assert!(
        toks.iter()
            .any(|t| matches!(&t.kind, TokenKind::Str(s) if s == "unterminated"))
    );
    assert_eq!(errs.len(), 1);
    assert_eq!((errs[0].line, errs[0].column), (1, 9));
    assert_eq!(
        errs[0].code,
        asc_parser::lexer::tokenize("var s = \"x\n\"")
            .unwrap_err()
            .code
    );
}

#[test]
fn unicode_identifier_classes_beyond_the_obvious() {
    // Alphabetic (Lu/Ll/Lo and the Nl/Other_Alphabetic classes) starts an
    // identifier in every script the probe sweep covered; the manual
    // rescan in `cursor.rs` keeps the Rust table authoritative.
    for src in [
        "\u{2160}",
        "a\u{2160}",
        "\u{b5}x",
        "\u{ff21}\u{ff22}",
        "\u{1e9e}",
        "a\u{1e9e}",
        "\u{212a}abc",
        "\u{aa}",
        "a\u{aa}d",
    ] {
        let toks = tokenize(src).unwrap_or_else(|e| panic!("{src:?}: {e}"));
        assert!(
            matches!(&toks[0].kind, TokenKind::Ident(s) if s == src),
            "{src:?} should lex as one identifier, got {:?}",
            toks[0].kind
        );
    }
    // Astral letter (Deseret, Lu) as a start char.
    assert_eq!(kinds("\u{10400}abc"), vec![ident("\u{10400}abc")]);
    // Non-ASCII digits (Nd), joiners (Cf), connector punctuation (Pc)
    // and emoji (So) are not identifier parts: bare error at the char,
    // with byte offsets but char columns.
    for (src, offset, column) in [
        ("\u{1d7d8}", 0, 1),
        ("a\u{1d7d8}b", 1, 2),
        ("a\u{200c}b", 1, 2),
        ("\u{203f}a", 0, 1),
        ("\u{1f600}abc", 0, 1),
        ("a\u{1f600}b", 1, 2),
    ] {
        let err = tokenize(src).unwrap_err();
        assert_eq!(
            (err.offset, err.line, err.column, err.message.as_str()),
            (offset, 1, column, "Syntax error."),
            "{src:?}"
        );
    }
}

#[test]
fn error_positions_multiline_and_multibyte() {
    // Error line/column track the real source position; offsets are bytes.
    for (src, offset, line, column) in [
        ("a\n#", 2, 2, 1),
        ("ab\n\n#", 4, 3, 1),
        ("a \u{20ac}", 2, 1, 3),
        ("\u{e9} #", 3, 1, 3),
        ("\u{4e2d} # x", 4, 1, 3),
    ] {
        let err = tokenize(src).unwrap_err();
        assert_eq!(
            (err.offset, err.line, err.column, err.message.as_str()),
            (offset, line, column, "Syntax error."),
            "{src:?}"
        );
    }
    // Recovery continues on the next line after skipping the bad char.
    let (toks, errs) = asc_parser::lexer::tokenize_all("a\n#\nb");
    assert_eq!(
        toks.iter().map(|t| t.kind.clone()).collect::<Vec<_>>(),
        vec![ident("a"), ident("b"), TokenKind::Eof]
    );
    assert!(toks[1].newline_before);
    assert_eq!((toks[1].span.line, toks[1].span.column), (3, 1));
    assert_eq!(
        errs.iter()
            .map(|e| (e.offset, e.line, e.column))
            .collect::<Vec<_>>(),
        vec![(2, 2, 1)]
    );
}

#[test]
fn slash_contexts_return_paren_and_call() {
    // Regex opens after `return` and `(`; division stays division after
    // an identifier in the same shapes.
    let toks = tokenize("return /a/g;").unwrap();
    assert!(matches!(
        &toks[1].kind,
        TokenKind::Regex { pattern, flags } if pattern == "a" && flags == "g"
    ));
    let toks = tokenize("( /a/ )").unwrap();
    assert!(matches!(&toks[1].kind, TokenKind::Regex { .. }));
    assert!(kinds("return a / b;").contains(&TokenKind::Slash));
    let ks = kinds("f(/re/, 1 / 2)");
    assert!(ks.iter().any(|k| matches!(k, TokenKind::Regex { .. })));
    assert!(ks.contains(&TokenKind::Slash));
    assert!(kinds("x = a /= 2;").contains(&TokenKind::SlashAssign));
}

#[test]
fn comment_tail_shapes() {
    // A line comment runs to EOF; a lone `/*/` never closes.
    assert_eq!(kinds("a//tail"), vec![ident("a")]);
    assert_eq!(kinds("//only"), Vec::<TokenKind>::new());
    assert_eq!(kinds("a/**//**/b"), vec![ident("a"), ident("b")]);
    let err = tokenize("a /*/ b").unwrap_err();
    assert_eq!(err.message, "/* found without matching */ .");
    assert_eq!((err.offset, err.line, err.column), (2, 1, 3));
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

#[test]
fn int_and_uint_suffixes_tokenize_as_numbers() {
    // Slice 37: `i`/`u` suffixes on integer forms only (Java
    // `Scanner.java` zero_state `:834-841`, decimalinteger_state
    // `:916-923`, hexinteger_state `:861-866`; fraction and
    // exponent states take only `d`/`m`), lowercase only,
    // accepted unconditionally (port has no `es4_numerics` switch).
    let toks = tokenize("5u 5i 0u 0i 123u 0123i 0x10u 0x10i 0XFFu 4294967295u").unwrap();
    let numbers: Vec<String> = toks
        .iter()
        .filter_map(|t| match &t.kind {
            TokenKind::Number(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        numbers,
        [
            "5u",
            "5i",
            "0u",
            "0i",
            "123u",
            "0123i",
            "0x10u",
            "0x10i",
            "0XFFu",
            "4294967295u"
        ]
    );
    // Fraction/exponent/`f`/uppercase forms split: number, then identifier.
    for (src, num, ident) in [
        ("1.5i", "1.5", "i"),
        ("1.5u", "1.5", "u"),
        ("1e3i", "1e3", "i"),
        ("1e3u", "1e3", "u"),
        ("5f", "5", "f"),
        ("5U", "5", "U"),
        ("5I", "5", "I"),
    ] {
        let toks = tokenize(src).unwrap();
        assert_eq!(
            toks[0].kind,
            TokenKind::Number(num.to_string()),
            "{src}: {toks:?}"
        );
        assert_eq!(
            toks[1].kind,
            TokenKind::Ident(asc_parser::Symbol::intern(ident)),
            "{src}"
        );
    }
}

#[test]
fn int_uint_suffix_parses_and_reject_forms_fail() {
    let wrap = |e: &str| {
        format!("package {{ public class C {{ public function f():Object {{ return {e}; }} }} }}")
    };
    for ok in [
        "5u",
        "5i",
        "0u",
        "123i",
        "0x10u",
        "0x10i",
        "-5u",
        "-5i",
        "4294967295u",
    ] {
        let src = wrap(ok);
        let prog = asc_parser::parser::parse(&src).expect("chumsky parse");
        assert!(
            format!("{prog:?}").contains("Number"),
            "accepted form {ok} parses to a number node"
        );
        asc_parser::parser::parse(&src).expect("handwritten parse");
    }
    for bad in [
        "1.5i", "1.5u", "1e3u", "5f", "1.5f", "5U", "5I", "5uu", "5ui",
    ] {
        let src = wrap(bad);
        assert!(
            asc_parser::parser::parse(&src).is_err(),
            "{bad} must reject (chumsky)"
        );
        assert!(
            asc_parser::parser::parse(&src).is_err(),
            "{bad} must reject (handwritten)"
        );
    }
}

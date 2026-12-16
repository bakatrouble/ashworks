//! Lexer tests (was `lexer.rs` unit tests).

use asc_frontend::lexer::{TokenKind, tokenize};

#[test]
fn logos_longest_matches_and_number_boundaries() {
    let tokens = tokenize("café >>>= 0x12; x = .5e+2; y = 1e+z;").unwrap();
    let kinds: Vec<_> = tokens.iter().map(|token| &token.kind).collect();
    assert_eq!(*kinds[0], TokenKind::Ident("café".to_string()));
    assert_eq!(*kinds[1], TokenKind::ShrUAssign);
    assert_eq!(*kinds[2], TokenKind::Number("0x12".to_string()));
    assert_eq!(*kinds[6], TokenKind::Number(".5e+2".to_string()));
    assert_eq!(*kinds[10], TokenKind::Number("1".to_string()));
    assert_eq!(*kinds[11], TokenKind::Ident("e".to_string()));
    assert_eq!((tokens[1].span.offset, tokens[1].span.column), (6, 6));
}

#[test]
fn identifiers_follow_rust_unicode_tables() {
    let tokens = tokenize("a\u{0558}1 \u{0558}2").unwrap();
    assert_eq!(tokens[0].kind, TokenKind::Ident("a\u{0558}1".into()));
    assert_eq!(tokens[1].kind, TokenKind::Ident("\u{0558}2".into()));
}

#[test]
fn tokenizes_keywords_and_shapes() {
    let toks = tokenize("package foo { public var x:int = 1; }").unwrap();
    let kinds: Vec<String> = toks.iter().map(|t| format!("{}", t.kind)).collect();
    assert!(kinds.iter().any(|k| k == "'package'"));
    assert!(kinds.iter().any(|k| k == "'public'"));
    assert!(kinds.iter().any(|k| k == "';'"));
}

#[test]
fn tracks_newline_before() {
    let toks = tokenize("var a = 1\nvar b = 2").unwrap();
    let second_var = toks
        .iter()
        .filter(|t| matches!(t.kind, TokenKind::KwVar))
        .nth(1)
        .unwrap();
    assert!(second_var.newline_before);
}

#[test]
fn rejects_unterminated_string() {
    assert!(tokenize("\"abc").is_err());
}

#[test]
fn unterminated_cdata_is_plain_syntax_error() {
    // Reference-probed: an unterminated `<![CDATA[` (top-level or inside
    // an XML literal) is the bare lexical `Syntax error.`, as are other
    // `<!…>` markup declarations in E4X content.
    for src in [
        "var x:XML = <![CDATA[foo;",
        "var x:XML = <a><![CDATA[foo</a>;",
        "var x:XML = <a><?pi foo</a>;",
        "var x:XML = <a><!DOCTYPE foo></a>;",
    ] {
        let err = tokenize(src).expect_err(src);
        assert_eq!(err.message, "Syntax error.", "{src}");
    }
}

#[test]
fn regex_vs_division() {
    // Value position → regex (after `=`, `(`, `,`, `return`, start).
    let toks = tokenize("var re = /ab+c*/gi;").unwrap();
    assert!(matches!(
        &toks[3].kind,
        TokenKind::Regex { pattern, flags }
        if pattern == "ab+c*" && flags == "gi"
    ));
    // Division after identifier / number / `)` / `]` / `}`.
    for (src, want) in [
        ("a / b", TokenKind::Slash),
        ("a /= b", TokenKind::SlashAssign),
        ("10 / 2", TokenKind::Slash),
        ("(a) / 2", TokenKind::Slash),
        ("a[0] / 2", TokenKind::Slash),
        ("x = {a: 1} / 2", TokenKind::Slash),
    ] {
        let toks = tokenize(src).unwrap();
        assert!(
            toks.iter()
                .any(|t| std::mem::discriminant(&t.kind) == std::mem::discriminant(&want)),
            "{src} should lex a division"
        );
    }
    // Escaped `/` inside the body does not terminate it.
    let toks = tokenize("var r = /a\\/b/m;").unwrap();
    assert!(matches!(
        &toks[3].kind,
        TokenKind::Regex { pattern, flags }
        if pattern == "a\\/b" && flags == "m"
    ));
    // No flags is fine; `==` after a regex still lexes.
    let toks = tokenize("var ok = /x/ == y;").unwrap();
    assert!(matches!(&toks[3].kind, TokenKind::Regex { .. }));
}

#[test]
fn regex_flag_errors() {
    assert!(tokenize("var r = /a/gg;").is_err()); // duplicate flag
    assert!(tokenize("var r = /a/z;").is_err()); // unknown flag
    assert!(tokenize("var r = /abc;").is_err()); // unterminated
    assert!(tokenize("var r = /a\n/;").is_err()); // newline in body
}

#[test]
fn unterminated_regex_reports_at_regex_start() {
    // Reference (`kError_Lexical_General`): bare "Syntax error." at the
    // regex mark, not at the newline.
    let err = tokenize("var re:RegExp = /abc;\n").unwrap_err();
    assert_eq!(err.line, 1);
    assert_eq!(err.column, 17);
    assert_eq!(err.message, "Syntax error.");
    let err = tokenize("var r = /a\n/;").unwrap_err();
    assert_eq!((err.line, err.column), (1, 9));
    assert_eq!(err.message, "Syntax error.");
}

#[test]
fn unicode_identifiers_lex_without_panic() {
    // `caf\u{e9}`: the old byte-wise ident scan sliced mid-character.
    let toks = tokenize("var caf\u{e9}:String = \"x\";").unwrap();
    assert!(toks.iter().any(|t| matches!(
        &t.kind,
        TokenKind::Ident(name) if name == "caf\u{e9}"
    )));
    // String content keeps non-ASCII chars intact.
    let toks = tokenize("var s = \"caf\u{e9}\";").unwrap();
    assert!(toks.iter().any(|t| matches!(
        &t.kind,
        TokenKind::Str(text) if text == "caf\u{e9}"
    )));
}

#[test]
fn hex_literal_needs_a_digit() {
    // `0xZZ`: the reference reports the bare lexical error at the `0`.
    let err = tokenize("var v:* = 0xZZ;").unwrap_err();
    assert_eq!((err.line, err.column), (1, 11));
    assert_eq!(err.message, "Syntax error.");
    // Sanity: real hex still lexes.
    let toks = tokenize("var v:* = 0x1F;").unwrap();
    assert!(toks.iter().any(|t| matches!(
        &t.kind,
        TokenKind::Number(n) if n == "0x1F"
    )));
}

#[test]
fn unexpected_characters_are_bare_syntax_errors() {
    // Binary garbage / `#`: `kError_Lexical_SyntaxError`, one per char.
    let err = tokenize("#!/x;").unwrap_err();
    assert_eq!((err.line, err.column), (1, 1));
    assert_eq!(err.message, "Syntax error.");
}

#[test]
fn byte_order_mark_is_skipped() {
    // Leading BOMs never reach the parser (the reference strips them).
    // Only token kinds compare: the BOM shifts later spans.
    let kinds = |src: &str| {
        tokenize(src)
            .unwrap()
            .iter()
            .map(|t| format!("{}", t.kind))
            .collect::<Vec<_>>()
    };
    let plain = kinds("package { }");
    assert_eq!(plain, kinds("\u{FEFF}package { }"));
    assert_eq!(plain, kinds("\u{FEFF}\u{FEFF}\u{FEFF}package { }"));
    // A BOM-only file is an empty program.
    let only = tokenize("\u{FEFF}").unwrap();
    assert!(matches!(&only[..], [t] if matches!(t.kind, TokenKind::Eof)));
}

#[test]
fn hex_escape_decodes_to_char() {
    // `\x41` is `A` (the `w-strings-00` pool entry).
    let tokens = asc_frontend::lexer::tokenize("\"A\\x41\\n\"").expect("lexes");
    let text = tokens.iter().find_map(|t| match &t.kind {
        asc_frontend::lexer::TokenKind::Str(s) => Some(s.clone()),
        _ => None,
    });
    assert_eq!(text.as_deref(), Some("AA\n"));
}

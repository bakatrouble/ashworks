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
fn decimal_and_double_suffixes_tokenize_as_numbers() {
    // Slice 36: `m` (decimal) / `d` (double) suffixes are part
    // of the number token (Java `Scanner.java` numeric states,
    // lowercase only, never on hex), accepted unconditionally
    // in the port (no `es4_numerics` switch exists here).
    let toks = tokenize("1.5m 1m 1.5e3m .5m 123.m 1.5d 5d").unwrap();
    let numbers: Vec<String> = toks
        .iter()
        .filter_map(|t| match &t.kind {
            TokenKind::Number(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        numbers,
        ["1.5m", "1m", "1.5e3m", ".5m", "123.m", "1.5d", "5d"]
    );
    // Uppercase `M` is not a suffix: number, then identifier.
    let toks = tokenize("1.5M").unwrap();
    let kinds: Vec<&TokenKind> = toks.iter().map(|t| &t.kind).collect();
    assert_eq!(*kinds[0], TokenKind::Number("1.5".to_string()));
    assert_eq!(*kinds[1], TokenKind::Ident("M".to_string()));
}

#[test]
fn decimal_suffix_parses_and_reject_forms_fail() {
    let wrap = |e: &str| {
        format!("package {{ public class C {{ public function f():Object {{ return {e}; }} }} }}")
    };
    for ok in ["1.5m", "1m", "1.5e3m", ".5m", "1.5d", "-2.5m"] {
        let src = wrap(ok);
        let prog = asc_frontend::parser::parse(&src).expect("chumsky parse");
        assert!(
            format!("{prog:?}").contains("Number"),
            "accepted form {ok} parses to a number node"
        );
        asc_frontend::parser::parse_handwritten(&src).expect("handwritten parse");
    }
    for bad in ["1.5M", "1.5D", "0x1m", "1mm", "1e3i"] {
        let src = wrap(bad);
        assert!(
            asc_frontend::parser::parse(&src).is_err(),
            "{bad} must reject (chumsky)"
        );
        assert!(
            asc_frontend::parser::parse_handwritten(&src).is_err(),
            "{bad} must reject (handwritten)"
        );
    }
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

/// Token kinds with the trailing `Eof` stripped.
fn kinds(src: &str) -> Vec<TokenKind> {
    let mut toks = tokenize(src).unwrap();
    assert!(matches!(toks.pop().map(|t| t.kind), Some(TokenKind::Eof)));
    toks.into_iter().map(|t| t.kind).collect()
}

fn num(s: &str) -> TokenKind {
    TokenKind::Number(s.to_string())
}

fn ident(s: &str) -> TokenKind {
    TokenKind::Ident(s.to_string())
}

#[test]
fn number_edge_forms() {
    use TokenKind::*;
    // Exponent needs a digit after `e`/`E` and optional sign, exactly like
    // the reference number states: the rejected tail lexes as new tokens.
    for (src, want) in [
        ("1.", vec![num("1.")]),
        (".5", vec![num(".5")]),
        ("1.e3", vec![num("1.e3")]),
        ("5.e", vec![num("5."), ident("e")]),
        ("1e", vec![num("1"), ident("e")]),
        ("1e+", vec![num("1"), ident("e"), Plus]),
        ("1e-", vec![num("1"), ident("e"), Minus]),
        ("1e-2", vec![num("1e-2")]),
        (".5e", vec![num(".5"), ident("e")]),
        (".e5", vec![Dot, ident("e5")]),
        // No octal/binary/underscore/suffix forms: the literal text ends
        // where the reference states end, the rest is an identifier.
        ("0777", vec![num("0777")]),
        ("08", vec![num("08")]),
        ("0b101", vec![num("0"), ident("b101")]),
        ("0o17", vec![num("0"), ident("o17")]),
        ("00x12", vec![num("00"), ident("x12")]),
        ("1_000", vec![num("1"), ident("_000")]),
        ("123abc", vec![num("123"), ident("abc")]),
        ("1f", vec![num("1"), ident("f")]),
        // Slice 37: hexinteger_state takes `i`/`u`
        // (`Scanner.java:861-866`), so `0x1Fu` is one literal.
        ("0x1Fu", vec![num("0x1Fu")]),
        ("0XdeadBEEF", vec![num("0XdeadBEEF")]),
        // Hex digits stop at the dot; the fraction is a new number.
        // No hex-float `p` exponent and no suffix letters either.
        ("0x1.5", vec![num("0x1"), num(".5")]),
        ("0x1.5e3", vec![num("0x1"), num(".5e3")]),
        ("0x1p3", vec![num("0x1"), ident("p3")]),
        ("1.e+5", vec![num("1.e+5")]),
        ("1E5", vec![num("1E5")]),
        (".5e-2", vec![num(".5e-2")]),
        // One fractional part: a second dot starts the next number.
        ("1.5.6", vec![num("1.5"), num(".6")]),
        ("1.5e2.3", vec![num("1.5e2"), num(".3")]),
        ("1..2", vec![num("1."), num(".2")]),
        ("1...2", vec![num("1."), DotDot, num("2")]),
        // A Unicode letter after a number starts a new identifier.
        ("1\u{e9}", vec![num("1"), ident("\u{e9}")]),
        ("0x1\u{e9}", vec![num("0x1"), ident("\u{e9}")]),
        // The dot after `1` belongs to the number, not a member access.
        (
            "x = 1.toString();",
            vec![
                ident("x"),
                Assign,
                num("1."),
                ident("toString"),
                LParen,
                RParen,
                Semi,
            ],
        ),
    ] {
        assert_eq!(kinds(src), want, "{src}");
    }
}

#[test]
fn bare_hex_prefix_is_error_at_the_zero() {
    for src in ["0x", "0xZ", "var v:* = 0x;"] {
        let err = tokenize(src).unwrap_err();
        assert_eq!(err.message, "Syntax error.", "{src}");
        assert_eq!(err.line, 1, "{src}");
        assert_eq!(
            err.column,
            if src.starts_with("var") { 11 } else { 1 },
            "{src}"
        );
    }
    // Recovery skips the `0`, so `x` still surfaces as an identifier.
    let (toks, errs) = asc_frontend::lexer::tokenize_all("0x");
    assert_eq!(toks[0].kind, ident("x"));
    assert_eq!(errs.len(), 1);
    assert_eq!((errs[0].offset, errs[0].line, errs[0].column), (0, 1, 1));
    // The skipped `0` leaves the rest of the would-be literal intact.
    for (src, tail) in [("0xZ9", "xZ9"), ("0x_1", "x_1")] {
        let (toks, errs) = asc_frontend::lexer::tokenize_all(src);
        assert_eq!(toks[0].kind, ident(tail), "{src}");
        assert_eq!(errs.len(), 1, "{src}");
        assert_eq!(
            (errs[0].offset, errs[0].line, errs[0].column),
            (0, 1, 1),
            "{src}"
        );
    }
}

#[test]
fn punctuation_maximal_munch() {
    use TokenKind::*;
    for (src, want) in [
        (">>>=", vec![ShrUAssign]),
        (">>>", vec![ShrU]),
        (">>", vec![Shr]),
        (">>>>", vec![ShrU, Gt]),
        ("====", vec![EqEqEq, Assign]),
        ("!==", vec![BangEqEq]),
        ("**", vec![Star, Star]), // no power operator in the token set
        ("=>", vec![Arrow]),
        ("...", vec![DotDotDot]),
        ("....", vec![DotDotDot, Dot]),
        ("..", vec![DotDot]),
        ("..5", vec![DotDot, num("5")]),
        ("::", vec![ColonColon]),
        (":::", vec![ColonColon, Colon]),
        ("<<=", vec![ShlAssign]),
        ("<<<=", vec![Shl, LtEq]),
        ("+++", vec![PlusPlus, Plus]),
        ("&&=", vec![AmpAmp, Assign]),
        (">==", vec![GtEq, Assign]),
        // No `**=`, `||=`, `..=` or `->` compound in the token set: the
        // longest real operator wins and the tail lexes separately.
        ("**=", vec![Star, StarAssign]),
        ("&==", vec![AmpAssign, Assign]),
        ("||=", vec![PipePipe, Assign]),
        ("..=", vec![DotDot, Assign]),
        ("->", vec![Minus, Gt]),
        ("<=>", vec![LtEq, Gt]),
        (">>==", vec![ShrAssign, Assign]),
        ("....5", vec![DotDotDot, num(".5")]),
        (".....", vec![DotDotDot, DotDot]),
        // After an identifier `<` is relational, so `<<=` is one token.
        ("a<<=b", vec![ident("a"), ShlAssign, ident("b")]),
    ] {
        assert_eq!(kinds(src), want, "{src}");
    }
    let toks = tokenize("a >>>= b").unwrap();
    assert_eq!(toks[1].kind, TokenKind::ShrUAssign);
    assert_eq!(
        (toks[1].span.offset, toks[1].span.len, toks[1].span.column),
        (2, 4, 3)
    );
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

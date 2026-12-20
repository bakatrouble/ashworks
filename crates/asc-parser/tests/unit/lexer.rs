//! Lexer tests (was `lexer.rs` unit tests).

use ash_asc_parser::Symbol;
use ash_asc_parser::lexer::string::decode_string_escapes;
use ash_asc_parser::lexer::{TokenKind, tokenize};

#[test]
fn logos_longest_matches_and_number_boundaries() {
    let src = "café >>>= 0x12; x = .5e+2; y = 1e+z;";
    let tokens = tokenize(src).unwrap();
    let kinds: Vec<_> = tokens.iter().map(|token| &token.kind).collect();
    assert_eq!(*kinds[0], TokenKind::Ident(Symbol::intern("café")));
    assert_eq!(*kinds[1], TokenKind::ShrUAssign);
    assert_eq!(tokens[2].number_text(src), Some("0x12"));
    assert_eq!(tokens[6].number_text(src), Some(".5e+2"));
    assert_eq!(tokens[10].number_text(src), Some("1"));
    assert_eq!(*kinds[11], TokenKind::Ident(Symbol::intern("e")));
    assert_eq!((tokens[1].span.offset, tokens[1].span.column), (6, 6));
}

#[test]
fn decimal_and_double_suffixes_tokenize_as_numbers() {
    // Slice 36: `m`/`d` suffixes are part of the number token
    // (lowercase only, never on hex; accepted unconditionally).
    let src = "1.5m 1m 1.5e3m .5m 123.m 1.5d 5d";
    let toks = tokenize(src).unwrap();
    let numbers: Vec<&str> = toks.iter().filter_map(|t| t.number_text(src)).collect();
    assert_eq!(
        numbers,
        ["1.5m", "1m", "1.5e3m", ".5m", "123.m", "1.5d", "5d"]
    );
    // Uppercase `M` is not a suffix: number, then identifier.
    let src = "1.5M";
    let toks = tokenize(src).unwrap();
    let kinds: Vec<&TokenKind> = toks.iter().map(|t| &t.kind).collect();
    assert_eq!(toks[0].number_text(src), Some("1.5"));
    assert_eq!(*kinds[1], TokenKind::Ident(Symbol::intern("M")));
}

#[test]
fn decimal_suffix_parses_and_reject_forms_fail() {
    let wrap = |e: &str| {
        format!("package {{ public class C {{ public function f():Object {{ return {e}; }} }} }}")
    };
    for ok in ["1.5m", "1m", "1.5e3m", ".5m", "1.5d", "-2.5m"] {
        let src = wrap(ok);
        let prog = ash_asc_parser::parser::parse(&src).expect("chumsky parse");
        assert!(
            format!("{prog:?}").contains("Number"),
            "accepted form {ok} parses to a number node"
        );
        ash_asc_parser::parser::parse(&src).expect("handwritten parse");
    }
    for bad in ["1.5M", "1.5D", "0x1m", "1mm", "1e3i"] {
        let src = wrap(bad);
        assert!(
            ash_asc_parser::parser::parse(&src).is_err(),
            "{bad} must reject (chumsky)"
        );
        assert!(
            ash_asc_parser::parser::parse(&src).is_err(),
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
    let src = "var re = /ab+c*/gi;";
    let toks = tokenize(src).unwrap();
    assert_eq!(toks[3].regex_texts(src), Some(("ab+c*", "gi")));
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
    let src = "var r = /a\\/b/m;";
    let toks = tokenize(src).unwrap();
    assert_eq!(toks[3].regex_texts(src), Some(("a\\/b", "m")));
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
    let src = "var s = \"caf\u{e9}\";";
    let toks = tokenize(src).unwrap();
    assert!(
        toks.iter()
            .any(|t| t.string_text(src).is_some_and(|text| text == "caf\u{e9}"))
    );
}

#[test]
fn hex_literal_needs_a_digit() {
    // `0xZZ`: the reference reports the bare lexical error at the `0`.
    let err = tokenize("var v:* = 0xZZ;").unwrap_err();
    assert_eq!((err.line, err.column), (1, 11));
    assert_eq!(err.message, "Syntax error.");
    // Sanity: real hex still lexes.
    let src = "var v:* = 0x1F;";
    let toks = tokenize(src).unwrap();
    assert!(toks.iter().any(|t| t.number_text(src) == Some("0x1F")));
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

fn render_kind(kind: &TokenKind, src: &str) -> String {
    match kind {
        TokenKind::Number(span) => format!("Number({:?})", span.text(src)),
        TokenKind::Str(span) => format!("Str({:?})", decode_string_escapes(span.text(src))),
        TokenKind::Ident(s) => format!("Ident({:?})", s.as_str()),
        other => format!("{other:?}"),
    }
}

fn kinds(src: &str) -> Vec<String> {
    let mut toks = tokenize(src).unwrap();
    assert!(matches!(toks.pop().map(|t| t.kind), Some(TokenKind::Eof)));
    toks.iter().map(|t| render_kind(&t.kind, src)).collect()
}

fn num(s: &str) -> String {
    format!("Number({s:?})")
}

fn ident(s: &str) -> String {
    format!("Ident({s:?})")
}

fn tok(name: &str) -> String {
    name.to_string()
}

#[test]
fn number_edge_forms() {
    // Exponent needs a digit after `e`/`E` and optional sign, exactly like
    // the reference number states: the rejected tail lexes as new tokens.
    for (src, want) in [
        ("1.", vec![num("1.")]),
        (".5", vec![num(".5")]),
        ("1.e3", vec![num("1.e3")]),
        ("5.e", vec![num("5."), ident("e")]),
        ("1e", vec![num("1"), ident("e")]),
        ("1e+", vec![num("1"), ident("e"), tok("Plus")]),
        ("1e-", vec![num("1"), ident("e"), tok("Minus")]),
        ("1e-2", vec![num("1e-2")]),
        (".5e", vec![num(".5"), ident("e")]),
        (".e5", vec![tok("Dot"), ident("e5")]),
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
        ("1...2", vec![num("1."), tok("DotDot"), num("2")]),
        // A Unicode letter after a number starts a new identifier.
        ("1\u{e9}", vec![num("1"), ident("\u{e9}")]),
        ("0x1\u{e9}", vec![num("0x1"), ident("\u{e9}")]),
        // The dot after `1` belongs to the number, not a member access.
        (
            "x = 1.toString();",
            vec![
                ident("x"),
                tok("Assign"),
                num("1."),
                ident("toString"),
                tok("LParen"),
                tok("RParen"),
                tok("Semi"),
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
    let (toks, errs) = ash_asc_parser::lexer::tokenize_all("0x");
    assert_eq!(render_kind(&toks[0].kind, "0x"), ident("x"));
    assert_eq!(errs.len(), 1);
    assert_eq!((errs[0].offset, errs[0].line, errs[0].column), (0, 1, 1));
    // The skipped `0` leaves the rest of the would-be literal intact.
    for (src, tail) in [("0xZ9", "xZ9"), ("0x_1", "x_1")] {
        let (toks, errs) = ash_asc_parser::lexer::tokenize_all(src);
        assert_eq!(render_kind(&toks[0].kind, src), ident(tail), "{src}");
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
    for (src, want) in [
        (">>>=", vec![tok("ShrUAssign")]),
        (">>>", vec![tok("ShrU")]),
        (">>", vec![tok("Shr")]),
        (">>>>", vec![tok("ShrU"), tok("Gt")]),
        ("====", vec![tok("EqEqEq"), tok("Assign")]),
        ("!==", vec![tok("BangEqEq")]),
        ("**", vec![tok("Star"), tok("Star")]), // no power operator in the token set
        ("=>", vec![tok("Arrow")]),
        ("...", vec![tok("DotDotDot")]),
        ("....", vec![tok("DotDotDot"), tok("Dot")]),
        ("..", vec![tok("DotDot")]),
        ("..5", vec![tok("DotDot"), num("5")]),
        ("::", vec![tok("ColonColon")]),
        (":::", vec![tok("ColonColon"), tok("Colon")]),
        ("<<=", vec![tok("ShlAssign")]),
        ("<<<=", vec![tok("Shl"), tok("LtEq")]),
        ("+++", vec![tok("PlusPlus"), tok("Plus")]),
        ("&&=", vec![tok("AmpAmp"), tok("Assign")]),
        (">==", vec![tok("GtEq"), tok("Assign")]),
        // No `**=`, `||=`, `..=` or `->` compound in the token set: the
        // longest real operator wins and the tail lexes separately.
        ("**=", vec![tok("Star"), tok("StarAssign")]),
        ("&==", vec![tok("AmpAssign"), tok("Assign")]),
        ("||=", vec![tok("PipePipe"), tok("Assign")]),
        ("..=", vec![tok("DotDot"), tok("Assign")]),
        ("->", vec![tok("Minus"), tok("Gt")]),
        ("<=>", vec![tok("LtEq"), tok("Gt")]),
        (">>==", vec![tok("ShrAssign"), tok("Assign")]),
        ("....5", vec![tok("DotDotDot"), num(".5")]),
        (".....", vec![tok("DotDotDot"), tok("DotDot")]),
        // After an identifier `<` is relational, so `<<=` is one token.
        ("a<<=b", vec![ident("a"), tok("ShlAssign"), ident("b")]),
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
    let src = "\"A\\x41\\n\"";
    let tokens = ash_asc_parser::lexer::tokenize(src).expect("lexes");
    let text = tokens
        .iter()
        .find_map(|t| t.string_text(src).map(std::borrow::Cow::into_owned));
    assert_eq!(text.as_deref(), Some("AA\n"));
}

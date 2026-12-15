//! `input-buffer-probe` adaptation: ASC `InputBuffer`
//! (`macromedia/asc/parser/InputBuffer.java`) behavior as exposed
//! through the Rust scanner (`lexer/`).
//!
//! Matching arms asserted here (divergences recorded in
//! `docs/workflow/probe-adaptation.md`, util slice):
//!
//! * `escapeString` (`:549-680`, `PASS_ESCAPES_TO_BACKEND=false` in
//!   `Features.java:97`): `\'`/`\"` unescape to the quote, `\\` to a
//!   backslash, `\n`/`\t`/`\b`/`\f`/`\v` to their controls, `\xHH`
//!   (valid → the byte char, invalid → a literal `x` plus the kept
//!   digits), `\uXXXX` (valid → the char, invalid/partial → a
//!   literal `u` plus the kept digits), and any other escaped ASCII
//!   char unescapes to itself — the `scan_string` table in
//!   `lexer/string.rs`.
//! * `escapeUnicode` (`:500-543`, via `substringReplaceUnicodeEscapes`/
//!   `copyReplaceUnicodeEscapes`): a valid `\uXXXX` in XML text
//!   decodes to its char (`lexer/xml.rs` `decode_xml_text`).
//! * Line map (`buildLineMap` `:204-228`, `getLnNum` `:275-281`,
//!   `getColPos` `:750-754`): CRLF counts as one break, lines and
//!   columns are 1-based, and a trailing newline leaves a final
//!   empty line — the token `Span` line/column parity.
//! * Empty stream (`createBuffer` `:132-135`): an empty source is a
//!   single end-of-input position.
//! * `javaTypeOfToCharacterClass` (`:357-398`) letter categories:
//!   lowercase (`Ll`), other-letter (`Lo`) and `$`-led identifiers
//!   scan as single identifiers.

use asc_frontend::lexer::{TokenKind, decode_xml_text, tokenize};

fn first_str(src: &str) -> String {
    match tokenize(src)
        .expect("lexes")
        .into_iter()
        .find_map(|t| match t.kind {
            TokenKind::Str(s) => Some(s),
            _ => None,
        }) {
        Some(s) => s,
        None => panic!("no string token in {src:?}"),
    }
}

#[test]
fn string_escapes_match_escape_string_table() {
    // The probe's escape string minus its `\r` arms (`\r` alone is
    // dropped by `escapeString`'s fallthrough — recorded gap):
    // a \' b \" c \n d \t e \b g \f h \v i \x41 j \xZZ k \u0041 l
    // \uZZZZ m \u00G1 n \\ o \q
    let src = "\"a\\'b\\\"c\\nd\\te\\bg\\fh\\vi\\x41j\\xZZk\\u0041l\\uZZZZm\\u00G1n\\\\o\\q\"";
    assert_eq!(
        first_str(src),
        "a'b\"c\nd\te\u{8}g\u{c}h\u{b}iAjxZZkAluZZZZmu00G1n\\oq"
    );
}

#[test]
fn xml_text_unicode_escapes_decode_valid_sequences() {
    // `escapeUnicode` valid arm (`:532-537`): `\u0041` → `A`,
    // `\u00e9` → `é`; text without escapes is returned unchanged
    // (the `has_u_escape` short-circuit, `:503-506`).
    assert_eq!(decode_xml_text("XX\\u0041YY\\u00e9"), "XXAYY\u{e9}");
    assert_eq!(decode_xml_text("plain text"), "plain text");
}

#[test]
fn line_positions_treat_crlf_as_one_break() {
    // `buildLineMap` over "one\r\ntwo\nthree\n" is [0, 5, 9, 15]:
    // `getLnNum(0)=1`, `getLnNum(5)=2`, `getLineStartPos(5)=5`,
    // `getColPos(5)=1`, and the fake line at EOF is line 4
    // (`lb[line++] = pos` after the loop, `:224`).
    let tokens = tokenize("one\r\ntwo\nthree\n").expect("lexes");
    let spans: Vec<(usize, u32, u32)> = tokens
        .iter()
        .map(|t| (t.span.offset, t.span.line, t.span.column))
        .collect();
    assert_eq!(spans[0], (0, 1, 1), "one");
    assert_eq!(spans[1], (5, 2, 1), "two");
    assert_eq!(spans[2], (9, 3, 1), "three");
    assert_eq!(
        spans[3],
        (15, 4, 1),
        "EOF sits on the final empty line at column 1"
    );
    assert!(matches!(tokens[3].kind, TokenKind::Eof));
}

#[test]
fn empty_source_is_a_single_eof() {
    let tokens = tokenize("").expect("lexes");
    assert_eq!(tokens.len(), 1);
    assert!(matches!(tokens[0].kind, TokenKind::Eof));
    assert_eq!((tokens[0].span.line, tokens[0].span.column), (1, 1));
}

#[test]
fn identifier_letter_categories_scan_as_one_ident() {
    // Ll (`caf\u{e9}`), Lo (`\u{4e2d}`) and `$`-led identifiers are
    // single `Ident` tokens (`javaTypeOfToCharacterClass` Lu/Ll/Lo
    // arms and the ECMAScript `$` allowance).
    for (src, expected) in [
        ("caf\u{e9};", "caf\u{e9}"),
        ("\u{4e2d}x;", "\u{4e2d}x"),
        ("$x_1;", "$x_1"),
        ("_x;", "_x"),
    ] {
        let tokens = tokenize(src).expect("lexes");
        assert!(
            matches!(&tokens[0].kind, TokenKind::Ident(s) if s == expected),
            "{src:?} -> {:?}",
            tokens[0].kind
        );
    }
}

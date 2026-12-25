//! Typed lexical diagnostics: bare `Syntax error.` failures stamp
//! `AscCode::UnexpectedCharacter` and carry the offending character
//! through the tokenizer and parser.

use ash_asc_parser::AscCode;
use ash_asc_parser::lexer::tokenize;
use ash_asc_parser::parser::parse_all;

#[test]
fn unexpected_character_carries_code_found_and_stable_id() {
    let err = tokenize("\u{a7}").expect_err("placeholder char is a lexical error");
    assert_eq!(err.message, "Syntax error.");
    assert_eq!(err.code, AscCode::UnexpectedCharacter);
    assert_eq!(err.code.as_str(), "unexpected-character");
    assert_eq!(err.found, Some('\u{a7}'));
    assert_eq!(
        AscCode::Uncoded.as_str(),
        "uncoded",
        "stable ids cover Uncoded too"
    );
}

#[test]
fn bare_syntax_error_sites_stamp_the_offending_character() {
    for (src, found) in [
        ("#", '#'),
        ("a \u{20ac}", '\u{20ac}'),
        ("var x:XML = <![CDATA[foo;", '<'),
    ] {
        let err = tokenize(src).expect_err(src);
        assert_eq!(err.message, "Syntax error.", "{src:?}");
        assert_eq!(err.code, AscCode::UnexpectedCharacter, "{src:?}");
        assert_eq!(err.found, Some(found), "{src:?}");
    }
    // An unterminated regex literal reports at the opening `/`.
    let err = tokenize("return /abc\n").expect_err("regex failure");
    assert_eq!(err.code, AscCode::UnexpectedCharacter);
    assert_eq!(err.found, Some('/'));
}

#[test]
fn parse_all_preserves_lexer_code_and_found() {
    let src = "\u{a7}\u{a7}pop();";
    let errors = parse_all(src).expect_err("must reject");
    let lex_errors: Vec<_> = errors
        .iter()
        .filter(|error| error.message == "Syntax error.")
        .collect();
    assert_eq!(lex_errors.len(), 2, "{errors:?}");
    for error in lex_errors {
        assert_eq!(error.code, AscCode::UnexpectedCharacter);
        assert_eq!(error.found, Some('\u{a7}'));
    }
}

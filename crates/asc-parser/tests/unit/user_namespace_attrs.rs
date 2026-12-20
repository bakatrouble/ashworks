//! User-namespace attribute rule from `Parser.parseAnnotatedDirectiveOrStatement`
//! (`modules/asc/src/java/macromedia/asc/parser/Parser.java:4269-4375`):
//! a leading identifier followed by another identifier is an attribute list,
//! and a non-definition keyword after it is error 1071.

use ash_asc_parser::parser::parse_all;

#[test]
fn ident_ident_reports_annotatable_directive_error() {
    // Java: `x` is `isAttribute()`; `parseAttributeList()` (`:5005-5058`)
    // swallows `y`; the next token `=` is not a definition keyword, so
    // `:4370` reports the FIRST attribute and the captured directiveString.
    let errors = parse_all("x y = _sourceFunctionReturnValue;").expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [(
            1,
            3,
            "Syntax error: expected a definition keyword (such as function) after attribute x, not y."
        )],
        "got {errors:?}"
    );
}

#[test]
fn keyword_attribute_then_ident_keeps_first_attribute() {
    // `public broken fragment`: Java reports `public` (first attribute)
    // and the token right after it (`broken`), not the last attribute.
    let errors = parse_all("public broken fragment @@@").expect_err("must fail");
    assert!(
        errors.iter().any(|e| e.message
            == "Syntax error: expected a definition keyword (such as function) after attribute public, not broken."),
        "got {errors:?}"
    );
}

#[test]
fn newline_terminates_ident_instead_of_qualifying() {
    // `lookaheadSemicolon(mode)` (`:4304`): a line break makes the first
    // identifier a standalone expression statement (ASI).
    assert!(parse_all("x\ny").is_ok(), "two ASI statements are valid");
}

#[test]
fn ident_before_definition_keyword_still_parses() {
    // Namespace-qualified definitions (`ns var x`) remain legal.
    assert!(parse_all("x function f() {}").is_ok());
}

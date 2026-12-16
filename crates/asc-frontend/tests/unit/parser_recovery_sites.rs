//! Per-site recovery closure (FLEX-7 slice 3): object keys, `include`
//! filespecs, `default xml` heads, switch heads. Expected vecs were
//! probed against the reference `mxmlc`; Java productions cited per test.

// Handwritten-parser oracle: these cases pin the reference recovery
// cascades not yet ported to the Chumsky default.
use asc_frontend::parser::{parse_all_handwritten as parse_all, parse_handwritten as parse};

/// `parse_all` diagnostics as `"line:col message"` strings.
fn errs(src: &str) -> Vec<String> {
    parse_all(src)
        .expect_err("must fail")
        .iter()
        .map(|e| format!("{}:{} {}", e.line, e.column, e.message))
        .collect()
}

fn expect(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| (*l).to_string()).collect()
}

fn wrap_fn(body: &str) -> String {
    format!("package {{\npublic class Main {{\npublic function f():void {{\n{body}\n}}\n}}\n}}\n")
}

// ---------- object-literal keys (Parser.java:1834-1884) ----------

#[test]
fn object_key_bad_token_cascades_like_java() {
    // `parseFieldOrConfigName`: string/number shift, else
    // `parseIdentifier` (match IDENTIFIER + skiperror adopt), then
    // `match(COLON)` and the value expression cascade.
    assert_eq!(
        errs(&wrap_fn("var o = {@: 1};")),
        expect(&[
            "4:10 Syntax error: expecting identifier before atsign.",
            "4:14 Syntax error: expecting colon before rightbrace.",
            "4:14 Syntax error: expecting identifier before rightbrace.",
        ])
    );
    // Single-error `parse` keeps the first Java diagnostic.
    let single = parse(&wrap_fn("var o = {@: 1};")).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (4, 10, "Syntax error: expecting identifier before atsign.")
    );
}

#[test]
fn object_key_bad_token_adopts_following_identifier() {
    // skiperror(IDENTIFIER) adopts `b` as the key, so the rest of the
    // literal and the following statement parse (and report) normally.
    assert_eq!(
        errs(&wrap_fn("var o = {@: 1, b: 2};\nvar y@ = ;")),
        expect(&[
            "4:10 Syntax error: expecting identifier before atsign.",
            "5:6 Syntax error: expecting semicolon before atsign.",
        ])
    );
    assert_eq!(
        errs(&wrap_fn("var a = {@: 1};\nvar b = {@: 2};\nvar y@ = ;")),
        expect(&[
            "4:10 Syntax error: expecting identifier before atsign.",
            "4:14 Syntax error: expecting colon before rightbrace.",
            "4:14 Syntax error: expecting identifier before rightbrace.",
            "5:10 Syntax error: expecting identifier before atsign.",
            "5:14 Syntax error: expecting colon before rightbrace.",
            "5:14 Syntax error: expecting identifier before rightbrace.",
            "6:6 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

// ---------- include filespec (Parser.java:4528-4531, 4756-4779) ----------

#[test]
fn include_bad_filespec_reports_stringliteral() {
    let single = parse(&wrap_fn("include 123;")).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (4, 9, "Syntax error: expecting stringliteral before 123.")
    );
    let single = parse(&wrap_fn("include foo;")).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (4, 9, "Syntax error: expecting stringliteral before foo.")
    );
}

#[test]
fn include_bad_filespec_ends_block_like_java() {
    // Null directive breaks `parseDirectives` (Parser.java:4573): the
    // block reports its missing `}` at the next token, skips to close.
    assert_eq!(
        errs(&wrap_fn("include 123;\nvar y@ = ;")),
        expect(&[
            "4:9 Syntax error: expecting stringliteral before 123.",
            "5:1 Syntax error: expecting rightbrace before var.",
        ])
    );
    assert_eq!(
        errs(&wrap_fn("include 123;\ninclude foo;\nvar y@ = ;")),
        expect(&[
            "4:9 Syntax error: expecting stringliteral before 123.",
            "5:1 Syntax error: expecting rightbrace before include.",
        ])
    );
    assert_eq!(
        errs(&wrap_fn("include 123; var y@ = ;")),
        expect(&[
            "4:9 Syntax error: expecting stringliteral before 123.",
            "4:14 Syntax error: expecting rightbrace before var.",
        ])
    );
    // Adopted later string (`include 123 "x.as";`): the block still
    // ends (reference-probed, with and without the file present).
    assert_eq!(
        errs(&wrap_fn("include 123 \"x.as\";\nvar y@ = ;")),
        expect(&[
            "4:9 Syntax error: expecting stringliteral before 123.",
            "4:19 Syntax error: expecting rightbrace before semicolon.",
        ])
    );
    // Immediate `}`: no manufactured rightbrace error; the next
    // function still reports its own error.
    let src = "package {\npublic class Main {\npublic function f():void { include 123; }\npublic function g():void { var y@ = ; }\n}\n}\n";
    assert_eq!(
        errs(src),
        expect(&[
            "3:36 Syntax error: expecting stringliteral before 123.",
            "4:33 Syntax error: expecting semicolon before atsign.",
        ])
    );
    // EOF: stringliteral error, then one rightbrace per unclosed block.
    let src = "package {\npublic class Main {\npublic function f():void {\ninclude";
    assert_eq!(
        errs(src),
        expect(&[
            "5:1 Syntax error: expecting stringliteral before end of program.",
            "5:1 Syntax error: expecting rightbrace before end of program.",
            "5:1 Syntax error: expecting rightbrace before end of program.",
            "5:1 Syntax error: expecting rightbrace before end of program.",
        ])
    );
}

// ---------- default xml namespace (Parser.java:4226-4240) ----------

#[test]
fn default_xml_word_check_fires_only_before_namespace() {
    // `default foo namespace …`: the ExpectedXMLBeforeNameSpace error
    // (ErrorConstants.java:282) at the namespace token, then the rest
    // of the directive parses normally.
    let single = parse(&wrap_fn("default foo namespace = bar;")).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (4, 13, "Syntax error: expecting xml before namespace.")
    );
    assert_eq!(
        errs(&wrap_fn("default foo namespace = bar;\nvar y@ = ;")),
        expect(&[
            "4:13 Syntax error: expecting xml before namespace.",
            "5:6 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

#[test]
fn default_xml_missing_namespace_and_assign_cascade() {
    // `default foo = bar;`: no xml error (lookahead is `=`), then the
    // namespace/assign matches cascade Java-style.
    assert_eq!(
        errs(&wrap_fn("default foo = bar;")),
        expect(&[
            "4:13 Syntax error: expecting namespace before assign.",
            "5:1 Syntax error: expecting assign before rightbrace.",
            "5:1 Syntax error: expecting identifier before rightbrace.",
        ])
    );
    assert_eq!(
        errs(&wrap_fn("default foo = bar;\nvar y@ = ;")),
        expect(&[
            "4:13 Syntax error: expecting namespace before assign.",
            "5:1 Syntax error: expecting assign before var.",
            "5:10 Syntax error: expecting identifier before semicolon.",
        ])
    );
    assert_eq!(
        errs(&wrap_fn(
            "default foo = bar;\ndefault xml namespace = @;\nvar y@ = ;"
        )),
        expect(&[
            "4:13 Syntax error: expecting namespace before assign.",
            "5:1 Syntax error: expecting assign before default.",
            "5:26 Syntax error: expecting identifier before semicolon.",
            "6:6 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

#[test]
fn default_xml_no_word_cascades() {
    // `default namespace = bar;`: match(IDENTIFIER) fails at the
    // keyword; namespace/assign matches cascade.
    assert_eq!(
        errs(&wrap_fn("default namespace = bar;")),
        expect(&[
            "4:9 Syntax error: expecting identifier before namespace.",
            "4:24 Syntax error: expecting namespace before semicolon.",
            "5:1 Syntax error: expecting assign before rightbrace.",
            "5:1 Syntax error: expecting identifier before rightbrace.",
        ])
    );
    // Valid directive unchanged: only the following statement errors.
    assert_eq!(
        errs(&wrap_fn("default xml namespace = @;\nvar y@ = ;")),
        expect(&[
            "4:26 Syntax error: expecting identifier before semicolon.",
            "5:6 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

// ---------- switch case/default heads (Parser.java:3653-3678) ----------

#[test]
fn switch_head_garbage_eats_to_switch_close() {
    // `error(ExpectedCaseLabel)` + `skiperror(RIGHTBRACE)` +
    // unconditional `match(COLON)`: everything to the close is eaten,
    // then the statements after the switch report normally.
    let single = parse(&wrap_fn("switch (v) { var x = 1; }")).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (4, 14, "Expecting CaseLabel.")
    );
    assert_eq!(
        errs(&wrap_fn("switch (v) { var x = 1; }")),
        expect(&[
            "4:14 Expecting CaseLabel.",
            "4:25 Syntax error: expecting colon before rightbrace.",
        ])
    );
    assert_eq!(
        errs(&wrap_fn(
            "switch (v) { @: var x@ = ; case 1: var y@ = ; }\nvar z@ = ;"
        )),
        expect(&[
            "4:14 Expecting CaseLabel.",
            "4:47 Syntax error: expecting colon before rightbrace.",
            "5:6 Syntax error: expecting semicolon before atsign.",
        ])
    );
    // Control: a labeled statement inside a case body is fine.
    assert_eq!(
        errs(&wrap_fn(
            "switch (v) { case 1: var x@ = ; foo: bar; case 2: var y@ = ; }\nvar z@ = ;"
        )),
        expect(&[
            "4:27 Syntax error: expecting semicolon before atsign.",
            "4:56 Syntax error: expecting semicolon before atsign.",
            "5:6 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

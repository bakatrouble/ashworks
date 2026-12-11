//! Multi-error recovery (`parse_all`): the reference reports every error,
//! not just the first.

use asc_frontend::parser::parse_all;
use std::fmt::Write as _;

fn burst_source() -> String {
    let mut src = "package {\npublic class BURST {\npublic function f():void {\n".to_string();
    for i in 0..300 {
        let _ = writeln!(src, "var x{i}@ = ;");
    }
    src.push_str("}\n}\n}\n");
    src
}

#[test]
fn error_burst_reports_every_statement() {
    // The `mu-as-errburst` shape: 300 identical errors, one per line.
    let errors = parse_all(&burst_source()).expect_err("must fail");
    assert_eq!(errors.len(), 300, "got {}", errors.len());
    for (i, error) in errors.iter().enumerate() {
        let name_len = if i < 10 {
            2
        } else if i < 100 {
            3
        } else {
            4
        };
        // `var x{i}@`: the `@` column shifts with the name width.
        let i = u32::try_from(i).expect("300 fits in u32");
        assert_eq!((error.line, error.column), (4 + i, 4 + name_len + 1));
        assert_eq!(
            error.message,
            "Syntax error: expecting semicolon before atsign."
        );
    }
}

#[test]
fn recovery_reports_string_error_then_missing_braces() {
    // Reference-verified cascade (probed against mxmlc): an unterminated
    // string inside a function yields the string error, then one
    // missing-`}` error per unclosed block (function, class, package).
    let src = "package {\npublic class S {\npublic function f():void {\nvar s:String = \"abc;\ntrace(s);\n}\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(errors.len(), 4, "got {errors:?}");
    assert_eq!(
        (errors[0].line, errors[0].column, errors[0].message.as_str()),
        (
            4,
            16,
            "Syntax error: A string literal must be terminated before the line break."
        )
    );
    for error in &errors[1..] {
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (
                9,
                1,
                "Syntax error: expecting rightbrace before end of program."
            )
        );
    }
}

#[test]
fn recovery_matches_inject_squote_cascade() {
    // The `mu-as-inject-squote` shape (reference fingerprint): the string
    // error, then two missing-`}` errors at EOF. The attribute fragment
    // (`private v` before the recovered string) reports no extra diagnostic,
    // mirroring the reference's interleaved scanner/parser.
    let src = "package {\npublic class MuAsInjectSquote {\n    public function MuAsInjectSquote() {}\n    public function run():String { return \"hi\"; }\n    private v'ar count:int = 0;\n    public function add(a:int, b:int = 2, ...rest):int {\n        var s:String = \"a\\tb\\nc\";\n        if (a > 0) { count += a; } else { count -= 1; }\n        for (var i:int = 0; i < 3; i++) { count += i; }\n        return count + b;\n    }\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(errors.len(), 3, "got {errors:?}");
    assert_eq!(
        (errors[0].line, errors[0].column, errors[0].message.as_str()),
        (
            5,
            14,
            "Syntax error: A string literal must be terminated before the line break."
        )
    );
    for error in &errors[1..] {
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (
                14,
                1,
                "Syntax error: expecting rightbrace before end of program."
            )
        );
    }
}

#[test]
fn clean_programs_still_parse() {
    let src = "package { public class T { public function f():void { var x:int = 1; } } }";
    assert!(parse_all(src).is_ok());
}

#[test]
fn single_error_matches_parse() {
    // Without recovery pressure, `parse_all` agrees with `parse`.
    let src = "package { public class T { public function f():void { try { } } }";
    let single = asc_frontend::parser::parse(src).expect_err("must fail");
    let all = parse_all(src).expect_err("must fail");
    assert!(!all.is_empty());
    assert_eq!(all[0].message, single.message);
    assert_eq!((all[0].line, all[0].column), (single.line, single.column));
}

#[test]
fn skipped_block_does_not_end_enclosing_body() {
    // The `mu-lx-lone-finally` shape: the reference reports one error and
    // keeps the method body intact (`return` stays inside the method).
    let src = "package {\npublic class MuLxLoneFinally {\npublic function run():String {\nfinally {}\nreturn \"ok\";\n}\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(errors.len(), 1, "got {errors:?}");
    assert_eq!(errors[0].message, "Syntax error: finally is unexpected.");
    assert_eq!((errors[0].line, errors[0].column), (4, 1));
}

#[test]
fn end_of_input_error_points_past_last_line() {
    // Without a trailing newline the reference still reports end of input on
    // the line after the last one (`mu-pos-eof`).
    let src = "package {\npublic class X {\nvoid f( ";
    let errors = parse_all(src).expect_err("must fail");
    assert!(!errors.is_empty());
    for error in &errors {
        assert_eq!((error.line, error.column), (4, 1), "{error:?}");
    }
}

#[test]
fn catch_clause_reports_all_three_missing_tokens() {
    // The `mu-lx-catch-noparam` shape: `catch {}` reports the missing `(`
    // a name, and `)` all at the `{`, then parses the body normally.
    let src = "package {\npublic class C {\npublic function run():String {\ntry {} catch {}\nreturn \"ok\";\n}\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (4, 14, "Syntax error: expecting leftparen before leftbrace."),
            (
                4,
                14,
                "Syntax error: expecting identifier before leftbrace."
            ),
            (
                4,
                14,
                "Syntax error: expecting rightparen before leftbrace."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn call_at_end_of_input_reports_operand_then_paren() {
    // The `mu-pos-eof` shape (`void f( ` at EOF): the missing argument, the
    // `)`, and the two unclosed blocks.
    let src = "package {\npublic class X {\nvoid f( ";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                4,
                1,
                "Syntax error: expecting identifier before end of program."
            ),
            (
                4,
                1,
                "Syntax error: expecting rightparen before end of program."
            ),
            (
                4,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
            (
                4,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn bad_param_type_continues_to_the_paren_error() {
    // The `mu-as-inject-lbrack` shape: `b:in[` reports the bad type, then
    // the missing `)` after skipping to it.
    let src = "package {\npublic class C {\npublic function add(a:int, b:in[t = 2):int {\nreturn 1;\n}\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (3, 30, "Syntax error: in is not a valid type."),
            (
                3,
                32,
                "Syntax error: expecting rightparen before leftbracket."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn unterminated_comment_swallows_to_end_of_input() {
    // The `mu-lx-html-open` shape: `<!--` without `-->` is the plain
    // lexical error, and the unclosed constructs are reported missing.
    let src = "package {\npublic class C {\npublic function run():String {\n<!-- comment\nreturn \"ok\";\n}\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (4, 1, "Syntax error."),
            (
                9,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
            (
                9,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
            (
                9,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn nameless_function_reports_head_trio() {
    // `function ( {}`: the missing name, then the missing `(`, name and
    // `)` at the `{` (the `mu-burst-toplevel` line-6 shape).
    let src = "package {\nfunction ( {}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                2,
                10,
                "Syntax error: expecting identifier before leftparen."
            ),
            (2, 12, "Syntax error: expecting leftparen before leftbrace."),
            (
                2,
                12,
                "Syntax error: expecting identifier before leftbrace."
            ),
            (
                2,
                12,
                "Syntax error: expecting rightparen before leftbrace."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn recovery_matches_inject_lbrace_cascade() {
    // Reference-verified (mxmlc probes + `Parser.java` trace): an injected
    // `{` reports the semicolon/identifier pair, then parsing continues. A
    // same-line `var` continuation is silent (no third error), the brace is
    // scanned twice (two nested blocks), and each unclosed block reports
    // one missing-`}` at EOF.
    let src =
        "package {\npublic class P4 {\n    private var count:int {= 0; var y:int = 1;\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (3, 27, "Syntax error: expecting semicolon before leftbrace."),
            (3, 28, "Syntax error: expecting identifier before assign."),
            (
                6,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
            (
                6,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn recovery_parses_valid_code_after_inject_lbrace() {
    // The `mu-as-inject-lbrace` shape: members after the injected `{` parse
    // cleanly (no diagnostics on them); only the error pair plus one
    // missing-`}` per unclosed block is reported.
    let src = "package {\npublic class C {\n    private var count:int {= 0;\n    public function add():int { return 1; }\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (3, 27, "Syntax error: expecting semicolon before leftbrace."),
            (3, 28, "Syntax error: expecting identifier before assign."),
            (
                7,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
            (
                7,
                1,
                "Syntax error: expecting rightbrace before end of program."
            ),
        ],
        "got {errors:?}"
    );
}

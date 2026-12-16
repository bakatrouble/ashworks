//! Classic-`for` header recovery (FLEX-7 slice 4): Java
//! `parseVariableDefinition` does not match the header semicolon —
//! `parseForStatement`'s `match(SEMICOLON)` owns it
//! (`Parser.java:3826`, `:3871-3877`), including the `{`-retract that
//! leaves the condition's object literal single-open. Every expected
//! vec was probed against the reference `mxmlc`.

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

#[test]
fn for_var_gt_missing_in_brace_body_cascades_like_java() {
    // The slice-2/3 shape: gt error in the init type, then the header
    // semicolon match retracts at the body `{`, the condition parses
    // it as an object literal, and the rest cascades Java-style (9).
    let src = wrap_fn("for (var x:Vector.<int in y) { var z@ = ; }\nvar w@ = ;");
    assert_eq!(
        errs(&src),
        expect(&[
            "4:24 Syntax error: expecting greaterthan before in.",
            "4:30 Syntax error: expecting semicolon before leftbrace.",
            "4:32 Syntax error: expecting identifier before var.",
            "4:37 Syntax error: expecting colon before atsign.",
            "4:43 Syntax error: expecting identifier before rightbrace.",
            "5:1 Syntax error: expecting semicolon before var.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
            "6:1 Syntax error: expecting rightparen before rightbrace.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
        ])
    );
    let single = parse(&src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (4, 24, "Syntax error: expecting greaterthan before in.")
    );
}

#[test]
fn for_var_gt_missing_empty_brace_body_cascades_like_java() {
    let src = wrap_fn("for (var x:Vector.<int in y) {}\nvar w@ = ;");
    assert_eq!(
        errs(&src),
        expect(&[
            "4:24 Syntax error: expecting greaterthan before in.",
            "4:30 Syntax error: expecting semicolon before leftbrace.",
            "5:1 Syntax error: expecting semicolon before var.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
            "6:1 Syntax error: expecting rightparen before rightbrace.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
        ])
    );
}

#[test]
fn for_var_missing_semicolon_before_brace_cascades_like_java() {
    let src = wrap_fn("for (var x:int y) { var z@ = ; }\nvar w@ = ;");
    assert_eq!(
        errs(&src),
        expect(&[
            "4:16 Syntax error: expecting semicolon before y.",
            "4:21 Syntax error: expecting identifier before var.",
            "4:26 Syntax error: expecting colon before atsign.",
            "4:32 Syntax error: expecting identifier before rightbrace.",
            "5:1 Syntax error: expecting semicolon before var.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
            "6:1 Syntax error: expecting rightparen before rightbrace.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
        ])
    );
    let single = parse(&src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (4, 16, "Syntax error: expecting semicolon before y.")
    );
}

#[test]
fn for_var_gt_then_single_stmt_body_cascades_like_java() {
    // No braces: the header semicolon match eats the following
    // statement via skiperror, then cond/step/body cascade at `}`.
    let src = wrap_fn("for (var x:Vector.<int in y) trace(1);\nvar w@ = ;");
    assert_eq!(
        errs(&src),
        expect(&[
            "4:24 Syntax error: expecting greaterthan before in.",
            "5:1 Syntax error: expecting semicolon before var.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
            "6:1 Syntax error: expecting semicolon before rightbrace.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
            "6:1 Syntax error: expecting rightparen before rightbrace.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
        ])
    );
}

#[test]
fn for_var_gt_missing_close_control_unchanged() {
    // Already reference-exact before slice 4 (gt skip eats `= y;`):
    // pinned as a control for the terminator move.
    let src = wrap_fn("for (var x:Vector.<int = y; x; x++) {}\nvar w@ = ;");
    assert_eq!(
        errs(&src),
        expect(&[
            "4:24 Syntax error: expecting greaterthan before assign.",
            "4:29 Syntax error: expecting semicolon before x.",
            "4:35 Syntax error: expecting semicolon before rightparen.",
            "5:1 Syntax error: expecting rightparen before var.",
            "6:1 Syntax error: expecting identifier before rightbrace.",
        ])
    );
}

#[test]
fn valid_for_forms_unchanged() {
    // Controls (all reference-probed): valid headers in every form;
    // only the bad body/following statements report.
    let cases: Vec<(&str, Vec<String>)> = vec![
        (
            "for (var i:int = 0; i < 3; i++) { var z@ = ; }\nvar w@ = ;",
            expect(&[
                "4:40 Syntax error: expecting semicolon before atsign.",
                "5:6 Syntax error: expecting semicolon before atsign.",
            ]),
        ),
        (
            "for (var x in y) { var z@ = ; }\nvar w@ = ;",
            expect(&[
                "4:25 Syntax error: expecting semicolon before atsign.",
                "5:6 Syntax error: expecting semicolon before atsign.",
            ]),
        ),
        (
            "for each (var x in y) { var z@ = ; }\nvar w@ = ;",
            expect(&[
                "4:30 Syntax error: expecting semicolon before atsign.",
                "5:6 Syntax error: expecting semicolon before atsign.",
            ]),
        ),
        (
            "for (;;) { var z@ = ; }\nvar w@ = ;",
            expect(&[
                "4:17 Syntax error: expecting semicolon before atsign.",
                "5:6 Syntax error: expecting semicolon before atsign.",
            ]),
        ),
        (
            "for (i = 0; i < 3; i++) { var z@ = ; }\nvar w@ = ;",
            expect(&[
                "4:32 Syntax error: expecting semicolon before atsign.",
                "5:6 Syntax error: expecting semicolon before atsign.",
            ]),
        ),
        (
            "for (var x:Vector.<int> = y; x; x++) {}\nvar w@ = ;",
            expect(&["5:6 Syntax error: expecting semicolon before atsign."]),
        ),
        (
            "for (var i:int = 0; i < 3; i++) var z@ = ;\nvar w@ = ;",
            expect(&[
                "4:38 Syntax error: expecting semicolon before atsign.",
                "5:6 Syntax error: expecting semicolon before atsign.",
            ]),
        ),
    ];
    for (body, expected) in cases {
        assert_eq!(errs(&wrap_fn(body)), expected, "body: {body}");
    }
}

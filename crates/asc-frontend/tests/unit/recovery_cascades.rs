//! Reference-verified parser-recovery cascades (one per fabricated
//! mutation case): each test mirrors an exact `mxmlc` stderr shape,
//! established with probes against the reference compiler plus a trace of
//! the real Java ASC parser.

// Handwritten-parser oracle: these cases pin the reference recovery
// cascades not yet ported to the Chumsky default.
use asc_frontend::parser::parse_all_handwritten as parse_all;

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

#[test]
fn recovery_bare_identifier_before_block_is_silent() {
    // Parser.java:4324 takes the attribute temp path; `{` is absent from
    // the definition-keyword switch at :4350-4356, so the default branch at
    // :4378-4389 returns the statement silently. No semicolon diagnostic
    // and no re-injected brace, so a closed block leaves no EOF rightbrace
    // cascade. The remaining errors are the public-attribute check and the
    // trailing replacement-character lex error.
    let src = "foo {\npublic class A {\n}\n}\n\u{fffd}";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                2,
                1,
                "The public attribute can only be used inside a package."
            ),
            (5, 1, "Syntax error."),
        ],
        "got {errors:?}"
    );
}

#[test]
fn recovery_leading_star_attribute_error_anchors_after_ident() {
    // Parser.java:2147-2148 routes MULT_TOKEN through parseAttributeExpression
    // (`:2309-2316`), making `*` an attribute temp (IdentifierNode.java:89-92).
    // The error at Parser.java:4370 resolves via :265 and :287-290 to
    // positionOfMark(), which sits after the identifier consumed by
    // parseAttributeList (`:4341`, `:5005-5058`).
    let cases = [("*k;", 3), ("* k;", 4), ("*k'x';", 3)];
    for (src, column) in cases {
        let errors = parse_all(src).expect_err("must fail");
        assert_eq!(
            errors
                .iter()
                .map(|e| (e.line, e.column, e.message.as_str()))
                .collect::<Vec<_>>(),
            [(
                1,
                column,
                "Syntax error: expected a definition keyword (such as function) after attribute *, not k."
            )],
            "source {src:?}, got {errors:?}"
        );
    }
}

#[test]
fn recovery_matches_shebang_regex_cascade() {
    // Reference-verified (mxmlc probes): a `#!/usr/bin/env foo` line lexes
    // as `#` error, then `/usr/` hits the invalid-flag path (error at the
    // opening `/`, `b` eaten, `in` surfaces as a keyword and fails as an
    // operand), then `/env foo` dies at the newline (error at its `/`).
    let src = "package {\npublic class S {\n    public function run():String {\n        #!/usr/bin/env foo\n        return \"ok\";\n    }\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (4, 9, "Syntax error."),
            (4, 11, "Syntax error."),
            (4, 17, "Syntax error: expecting identifier before in."),
            (4, 19, "Syntax error."),
        ],
        "got {errors:?}"
    );
}

#[test]
fn recovery_regex_dup_flag_errors_once_at_slash() {
    // Reference-verified (mxmlc probes): `/x/gg` reports one bare error at
    // the opening `/` and discards the literal, so `var r = ;` fails next.
    let src = "package {\npublic class S {\n    public function run():void {\n        var r = /x/gg;\n    }\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (4, 17, "Syntax error."),
            (
                4,
                22,
                "Syntax error: expecting identifier before semicolon."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn recovery_matches_broken_metadata_cascade() {
    // Reference-verified (mxmlc + `Parser.java` trace): `[Bindable(` parses
    // as an array literal holding a call, so the missing `)`/`]` surface
    // at `class`/`{`; the eaten class leaves a bare block whose `private`
    // members fail attribute validation at their own positions.
    let src = "package {\nimport flash.utils.getTimer;\n/* block comment */\n[Bindable(\npublic class MuAsMetaBroken {\n    public namespace NS1;\n    private var rx:RegExp = /fo+(bar)?/gi;\n    private var doc:XML = <root/>;\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (5, 8, "Syntax error: expecting rightparen before class."),
            (
                5,
                29,
                "Syntax error: expecting rightbracket before leftbrace."
            ),
            (
                7,
                5,
                "The private attribute may be used only on class property definitions."
            ),
            (
                8,
                5,
                "The private attribute may be used only on class property definitions."
            ),
        ],
        "got {errors:?}"
    );
}

#[test]
fn attribute_validation_follows_block_kind() {
    // Java `checkAttribute`: `private` is fine in a class or interface,
    // rejected at package level and in functions; `public` needs a package.
    let class_ok = "package {\npublic class C {\n    private var x:int = 1;\n    public static function f():void {}\n}\n}\n";
    assert!(parse_all(class_ok).is_ok(), "class members must validate");
    let iface_ok = "package {\npublic interface I {\n    function f():void;\n}\n}\n";
    assert!(parse_all(iface_ok).is_ok(), "interface must validate");
    let pkg_bad = "package {\nprivate var x:int = 1;\n}\n";
    let errors = parse_all(pkg_bad).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [(
            2,
            1,
            "The private attribute may be used only on class property definitions."
        )],
        "got {errors:?}"
    );
    let func_bad = "package {\npublic class C {\n    public function f():void {\n        private var x:int = 1;\n    }\n}\n}\n";
    let errors = parse_all(func_bad).expect_err("must fail");
    assert!(
        errors.iter().any(|e| e.message
            == "The private attribute may be used only on class property definitions."),
        "got {errors:?}"
    );
}

#[test]
fn recovery_matches_burst_toplevel_cascade() {
    // Reference-verified (mxmlc + `Parser.java` trace): the top-level error
    // burst. After the unterminated `"` (whose recovery skips to `'`,
    // leaving `unclosed` line-initially cold), the non-attribute string
    // statement ends the directive with `null`, so the block reports the
    // missing `}` at `unclosed` and ends at EOF; the unclosed `/*` eats the
    // rest, reported as `/* found without matching */`.
    let src = "package {\n@@@\n}\n{\nvar 123 = 1;\nfunction ( {}\n\"unclosed\n'unclosed\n/* unclosed\n123abc;\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (2, 2, "Syntax error: expecting identifier before atsign."),
            (5, 5, "Syntax error: expecting identifier before 123."),
            (
                6,
                10,
                "Syntax error: expecting identifier before leftparen."
            ),
            (6, 12, "Syntax error: expecting leftparen before leftbrace."),
            (
                6,
                12,
                "Syntax error: expecting identifier before leftbrace."
            ),
            (
                6,
                12,
                "Syntax error: expecting rightparen before leftbrace."
            ),
            (
                7,
                1,
                "Syntax error: A string literal must be terminated before the line break."
            ),
            (8, 2, "Syntax error: expecting rightbrace before unclosed."),
            (9, 1, "/* found without matching */ ."),
        ],
        "got {errors:?}"
    );
}

#[test]
fn recovery_matches_trynaked_cascade() {
    // Reference-verified (`as3-z-trynaked-00`): `try { … }` without
    // catch/finally reports the missing clause at the following
    // statement, then the `;` after that statement raises the
    // rightbrace cascade at the semicolon.
    let src = "package {\nimport flash.display.Sprite;\npublic class As3ztrynaked00 extends Sprite {\npublic function As3ztrynaked00() {\ntry {\ntrace(1);\n}\ntrace(2);\n}\n}\n}\n";
    let errors = parse_all(src).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [
            (8, 1, "Syntax error: expecting a catch or a finally clause."),
            (8, 9, "Syntax error: expecting rightbrace before semicolon."),
        ],
        "got {errors:?}"
    );
}

#[test]
fn stray_closer_after_reference_statement_expects_identifier() {
    // Reference-probed (`mu-as-inject-rparen`): a stray `)`/`]` after a
    // reference-like expression statement reports `expecting identifier
    // before …`; in assignment/return position it stays semicolon.
    let wrap = |stmt: &str| {
        format!("package {{\npublic class T {{\npublic function f():void {{\n{stmt}\n}}\n}}\n}}\n")
    };
    let errors = parse_all(&wrap("co)unt;")).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [(
            4,
            3,
            "Syntax error: expecting identifier before rightparen."
        )],
        "got {errors:?}"
    );
    let errors = parse_all(&wrap("x = co)unt;")).expect_err("must fail");
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.line, e.column, e.message.as_str()))
            .collect::<Vec<_>>(),
        [(4, 7, "Syntax error: expecting semicolon before rightparen.")],
        "got {errors:?}"
    );
}

#[test]
fn non_recovery_try_without_catch_stays_single_error() {
    // The non-recovery `parse` path keeps only the first error.
    let src = "package {\npublic class T {\npublic function f():void {\ntry {\n}\n}\n}\n}\n";
    let err = asc_frontend::parser::parse(src).expect_err("must fail");
    assert_eq!(
        err.message,
        "Syntax error: expecting a catch or a finally clause."
    );
}

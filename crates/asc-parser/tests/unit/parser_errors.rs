//! Reference-shaped syntax diagnostics (Java `Parser`/`Scanner` wordings).

use ash_asc_parser::parser::{parse, parse_mxml_script};

fn message(src: &str) -> (u32, u32, String) {
    let err = parse(src).unwrap_err();
    (err.line, err.column, err.message)
}

#[test]
fn try_without_catch_or_finally() {
    // `kError_Parser_ExpectingCatchOrFinally`.
    let (line, col, msg) =
        message("package { public class T { public function f():void { try { } } } }");
    assert_eq!((line, col), (1, 63));
    assert_eq!(msg, "Syntax error: expecting a catch or a finally clause.");
}

#[test]
fn script_body_parses_as_class_fragment() {
    // MXML `<Script>` bodies copy into the generated component class:
    // `public` members (and `[Bindable]`) parse at top level there,
    // while the bare-program parse rejects `public` outside a package.
    let src = "import mx.controls.Alert;\n[Bindable]\npublic var title:String = \"hi\";\npublic function go():String { return title; }\n";
    assert!(
        parse(src).is_err(),
        "bare program must reject top-level public"
    );
    let program = parse_mxml_script(src).expect("script body parses as class fragment");
    let names: Vec<String> = program
        .statements
        .iter()
        .filter_map(|stmt| match &stmt.kind {
            ash_asc_parser::ast::StmtKind::Var(var) => {
                var.bindings.first().map(|b| b.name.to_string())
            }
            ash_asc_parser::ast::StmtKind::Function(func) => func.name.map(|name| name.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["title", "go"]);
}

#[test]
fn stray_token_reports_expected_identifier() {
    // `kError_Parser_ExpectedToken` with the `identifier` class name.
    let (line, col, msg) = message("package { }\n@@@");
    assert_eq!((line, col), (2, 2));
    assert_eq!(msg, "Syntax error: expecting identifier before atsign.");
}

#[test]
fn anonymous_function_declaration_needs_a_name() {
    // `public function(…`: the `(` is reported, like the reference.
    let (line, col, msg) = message(
        "package { public class T { public function( add:int):void {} public function T() {} } }",
    );
    assert_eq!((line, col), (1, 43));
    assert_eq!(msg, "Syntax error: expecting identifier before leftparen.");
}

#[test]
fn for_header_needs_a_left_paren() {
    // Fixed `kError_Parser_ExpectedLeftParen`, not the generic shape.
    let (line, col, msg) = message(
        "package { public class T { public function f():void { for eachx (var i in []) {} } } }",
    );
    assert_eq!((line, col), (1, 59));
    assert_eq!(
        msg,
        "Syntax error: expecting left parenthesis before the identifier."
    );
}

#[test]
fn catch_header_reports_each_missing_token() {
    // `catch {}`: the first error names the missing `(`.
    let (line, col, msg) =
        message("package { public class T { public function f():void { try {} catch {} } } }");
    assert_eq!((line, col), (1, 68));
    assert_eq!(msg, "Syntax error: expecting leftparen before leftbrace.");
}

#[test]
fn extra_top_level_brace_is_extra_characters() {
    // `kError_Parser_ExtraCharsAfterEndOfProgram`.
    let (line, col, msg) = message("package { public class T {} } }");
    assert_eq!((line, col), (1, 31));
    assert_eq!(
        msg,
        "Syntax error: extra characters found after end of program."
    );
}

#[test]
fn keyword_in_param_type_is_not_a_valid_type() {
    // `kError_Parser_keywordInsteadOfTypeExpr` with the class name.
    let (line, col, msg) = message(
        "package { public class T { public function f(a:in):void {} public function T() {} } }",
    );
    assert_eq!((line, col), (1, 48));
    assert_eq!(msg, "Syntax error: in is not a valid type.");
}

#[test]
fn missing_semicolon_before_stray_token() {
    // `1.2.3`: the `.3` number abuts the statement.
    let (line, col, msg) = message(
        "package { public class T { public function f():void { var v:Number = 1.2.3; } } }",
    );
    assert_eq!((line, col), (1, 73));
    assert_eq!(msg, "Syntax error: expecting semicolon before .3.");
}

#[test]
fn lone_finally_is_unexpected() {
    // `kError_Parser_ExpectedPrimaryExprBefore`.
    let (line, col, msg) =
        message("package { public class T { public function f():void { finally {} } } }");
    assert_eq!((line, col), (1, 55));
    assert_eq!(msg, "Syntax error: finally is unexpected.");
}

#[test]
fn prefix_inc_needs_an_identifier_operand() {
    // `--` then `>`: the operand must start a reference.
    let (line, col, msg) =
        message("package { public class T { public function f():void { var v:int = 1; --> } } }");
    assert_eq!((line, col), (1, 72));
    assert_eq!(
        msg,
        "Syntax error: expecting identifier before greaterthan."
    );
}

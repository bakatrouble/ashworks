//! Missing-`>` recovery (`parse_all`, FLEX-7 slice 2): the gt-close was
//! the one expect-production that still aborted the parse in recovery
//! mode, dropping follow-on diagnostics and, in class headers, the
//! enclosing package context. Every expected vec below was probed
//! against the reference `mxmlc` (same counts, positions, wording).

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

#[test]
fn missing_gt_in_param_type_reports_paren_cascade_and_next_function() {
    // Before: 3 errors (the gt error aborted the function head).
    let src = "package {\npublic class Main {\npublic function a(x:Vector.<):void {}\npublic function b():void { var y@ = ; }\n}\n}\n";
    assert_eq!(
        errs(src),
        expect(&[
            "3:29 Syntax error: expecting identifier before rightparen.",
            "3:36 Syntax error: expecting greaterthan before leftbrace.",
            "3:36 Syntax error: expecting rightparen before leftbrace.",
            "4:33 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

#[test]
fn missing_gt_in_class_header_keeps_package_context() {
    // Before: 4 errors (spurious `public attribute` error after the
    // aborted header dropped the package block kind).
    let src = "package {\npublic class A extends Vector.< { }\npublic class Main { public function g():void { var y@ = ; } }\n}\n";
    assert_eq!(
        errs(src),
        expect(&[
            "2:33 Syntax error: expecting identifier before leftbrace.",
            "2:33 Syntax error: expecting greaterthan before leftbrace.",
            "3:53 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

#[test]
fn interface_bad_sig_gt_close_cascade_is_bounded() {
    // Reference consumes the rest of the interface into the cascade
    // (3 errors for both shapes); before: 4 and 2, port-worded.
    let expected = expect(&[
        "3:22 Syntax error: expecting identifier before rightparen.",
        "4:1 Syntax error: expecting greaterthan before function.",
        "5:1 Syntax error: expecting rightparen before rightbrace.",
    ]);
    let bad_sigs = "package {\npublic interface Main {\nfunction a(x:Vector.<):void;\nfunction b(y:Vector.<):void;\n}\n}\n";
    let bad_then_good = "package {\npublic interface Main {\nfunction a(x:Vector.<):void;\nfunction ok():void;\n}\n}\n";
    assert_eq!(errs(bad_sigs), expected);
    assert_eq!(errs(bad_then_good), expected);
}

#[test]
fn two_bad_param_types_in_one_function_report_both() {
    let src = "package {\npublic class Main {\npublic function a(x:Vector.<, y:Vector.<):void {}\npublic function b():void { var y@ = ; }\n}\n}\n";
    assert_eq!(
        errs(src),
        expect(&[
            "3:29 Syntax error: expecting identifier before comma.",
            "3:32 Syntax error: expecting greaterthan before colon.",
            "3:48 Syntax error: expecting rightparen before leftbrace.",
            "4:33 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

#[test]
fn missing_gt_at_eof_cascades_to_unclosed_blocks() {
    let src = "package {\npublic class Main {\npublic function f(a:Vector.<";
    assert_eq!(
        errs(src),
        expect(&[
            "4:1 Syntax error: expecting identifier before end of program.",
            "4:1 Syntax error: expecting greaterthan before end of program.",
            "4:1 Syntax error: expecting rightparen before end of program.",
            "4:1 Syntax error: expecting rightbrace before end of program.",
            "4:1 Syntax error: expecting rightbrace before end of program.",
        ])
    );
}

#[test]
fn brace_less_function_at_eof_is_silent() {
    // Reference reports only the two unclosed blocks; the
    // non-recovery `parse` agrees on the first diagnostic.
    let src = "package {\npublic class Main {\npublic function f():void";
    assert_eq!(
        errs(src),
        expect(&[
            "4:1 Syntax error: expecting rightbrace before end of program.",
            "4:1 Syntax error: expecting rightbrace before end of program.",
        ])
    );
    let single = parse(src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (
            4,
            1,
            "Syntax error: expecting rightbrace before end of program."
        )
    );
}

#[test]
fn missing_brace_midfile_recovers_to_next_member() {
    // `parse` keeps the single missing-brace error; `parse_all`
    // records it, skips the rest of the would-be body statement,
    // and still reports the next member's own error (reference: 2).
    let src = "package {\npublic class Main {\npublic function f():void var x@ = ;\npublic function g():void { var y@ = ; }\n}\n}\n";
    assert_eq!(
        errs(src),
        expect(&[
            "3:26 Syntax error: missing left brace ({) before the function body.",
            "4:33 Syntax error: expecting semicolon before atsign.",
        ])
    );
    let single = parse(src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (
            3,
            26,
            "Syntax error: missing left brace ({) before the function body."
        )
    );
}

#[test]
fn single_error_gt_close_uses_java_wording() {
    // Non-recovery first diagnostic: Java `match(GREATERTHAN_TOKEN)`
    // shape at the position the old port wording occupied.
    let src = "package { public class T { public function f(a:Vector.<int):void {} } }";
    let single = parse(src).expect_err("must fail");
    assert_eq!(
        (single.line, single.column, single.message.as_str()),
        (
            1,
            59,
            "Syntax error: expecting greaterthan before rightparen."
        )
    );
}

#[test]
fn nested_generics_and_shift_splitting_still_parse() {
    let src = "package {\npublic class Main {\npublic function f():void {\nvar v:Vector.<Vector.<int>> = null;\nvar w = new Vector.<Vector.<int>>();\nvar b:int = (1 >> 2) > 1 ? 1 : 0;\n}\n}\n}\n";
    assert!(parse_all(src).is_ok(), "valid generics must parse clean");
}

#[test]
fn independent_errors_across_members_and_functions() {
    let members = "package {\npublic class Main {\npublic var a@ = 1;\npublic var b@ = 2;\n}\n}\n";
    assert_eq!(
        errs(members),
        expect(&[
            "3:13 Syntax error: expecting semicolon before atsign.",
            "4:13 Syntax error: expecting semicolon before atsign.",
        ])
    );
    let functions = "package {\npublic class Main {\npublic function f():void { var x@ = ; }\npublic function g():void { var y@ = ; }\n}\n}\n";
    assert_eq!(
        errs(functions),
        expect(&[
            "3:33 Syntax error: expecting semicolon before atsign.",
            "4:33 Syntax error: expecting semicolon before atsign.",
        ])
    );
}

#[test]
fn single_garbage_construct_reports_one_error() {
    // Cascade bound: one bad token run is one diagnostic, not N.
    let src = "package {\npublic class Main {\npublic function f():void {\n@@@@\n}\n}\n}\n";
    assert_eq!(
        errs(src),
        expect(&["4:2 Syntax error: expecting identifier before atsign."])
    );
}

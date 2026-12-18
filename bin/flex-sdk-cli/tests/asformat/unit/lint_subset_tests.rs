//! Non-default syntactic subset rules (FLEX-21 follow-up):
//! positive cases with exact positions, clean cases pinning
//! each Royale rule's exclusions, default-off guards, and
//! suppression checks. Helpers mirror `lint_tests`.

use flex_sdk_cli::asformat::{Diagnostic, LintOptions, RuleId, lint_source};

fn lint_only(src: &str, rule: RuleId) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::only(&[rule])).unwrap()
}

fn lint_all(src: &str) -> Vec<Diagnostic> {
    lint_source(src, &LintOptions::default()).unwrap()
}

fn the_only(src: &str, rule: RuleId) -> Diagnostic {
    let diags = lint_only(src, rule);
    assert_eq!(diags.len(), 1, "{src:?} ({rule:?}): {diags:?}");
    diags.into_iter().next().unwrap()
}

fn assert_none(src: &str, rule: RuleId) {
    let diags = lint_only(src, rule);
    assert!(diags.is_empty(), "{src:?} ({rule:?}): {diags:?}");
}

fn at(diag: &Diagnostic, line: u32, column: u32) {
    assert_eq!(
        (diag.line, diag.column),
        (line, column),
        "wrong position for {}: {diag:?}",
        diag.rule_name()
    );
}

/// Default-off guard for the non-default subset: the violating
/// shapes below produce no finding for `rule` under the default
/// options (opt-in only via `--enable` / config).
fn assert_default_off(src: &str, rule: RuleId) {
    let diags = lint_all(src);
    assert!(
        diags.iter().all(|d| d.rule != Some(rule)),
        "{src:?} fired {rule:?} by default: {diags:?}"
    );
}

#[test]
fn no_trace_flags_bare_trace_calls_only() {
    let diag = the_only("trace(x);\n", RuleId::NoTrace);
    at(&diag, 1, 1);
    assert_eq!(diag.message, "Must not call trace() function");
    // Member calls are Royale-excluded (parent is member access).
    assert_none("obj.trace(x);\n", RuleId::NoTrace);
    assert_none("this.trace(x);\n", RuleId::NoTrace);
    // Not a call, and `new` is not a function call node here.
    assert_none("trace;\n", RuleId::NoTrace);
    assert_default_off("trace(x);\n", RuleId::NoTrace);
    assert_none("// @linter:off\ntrace(x);\n", RuleId::NoTrace);
}

#[test]
fn no_wildcard_import_flags_star_imports() {
    let diag = the_only("import a.b.*;\n", RuleId::NoWildcardImport);
    at(&diag, 1, 1);
    assert_eq!(diag.message, "Must not use wildcard import");
    assert_none("import a.b.C;\n", RuleId::NoWildcardImport);
    assert_default_off("import a.b.*;\n", RuleId::NoWildcardImport);
    assert_none("// @linter:off\nimport a.b.*;\n", RuleId::NoWildcardImport);
}

#[test]
fn class_name_pattern_checks_class_names() {
    let diag = the_only(
        "package p {\npublic class widget {}\n}\n",
        RuleId::ClassName,
    );
    at(&diag, 2, 14);
    assert_eq!(
        diag.message,
        "Class name does not match the pattern '^[A-Z][a-zA-Z0-9]*$'"
    );
    assert_none(
        "package p {\npublic class Widget {}\n}\n",
        RuleId::ClassName,
    );
    assert_default_off(
        "package p {\npublic class widget {}\n}\n",
        RuleId::ClassName,
    );
    assert_none(
        "// @linter:off\npackage p {\npublic class widget {}\n}\n",
        RuleId::ClassName,
    );
}

#[test]
fn interface_name_pattern_checks_interface_names() {
    let diag = the_only(
        "package p {\npublic interface Widgetable {}\n}\n",
        RuleId::InterfaceName,
    );
    at(&diag, 2, 18);
    assert_eq!(
        diag.message,
        "Interface name does not match the pattern '^I[A-Z][a-zA-Z0-9]*$'"
    );
    assert_none(
        "package p {\npublic interface IWidgetable {}\n}\n",
        RuleId::InterfaceName,
    );
    assert_default_off(
        "package p {\npublic interface Widgetable {}\n}\n",
        RuleId::InterfaceName,
    );
}

#[test]
fn package_name_pattern_checks_package_segments() {
    let diag = the_only(
        "package Com.Example {\npublic class C {}\n}\n",
        RuleId::PackageName,
    );
    at(&diag, 1, 1);
    assert_eq!(
        diag.message,
        "Package name 'Com.Example' does not match the pattern \
         '^[a-z][a-zA-Z0-9]*(\\.[a-z][a-zA-Z0-9]*)*$'"
    );
    assert_none(
        "package com.example {\npublic class C {}\n}\n",
        RuleId::PackageName,
    );
    // Script-style unit: no package node, nothing to check.
    assert_none("var a = 1;\n", RuleId::PackageName);
    assert_default_off(
        "package Com.Example {\npublic class C {}\n}\n",
        RuleId::PackageName,
    );
}

#[test]
fn function_name_pattern_skips_constructors_and_anonymous() {
    let src = "package p {\npublic class C {\npublic function DoIt():void {}\n}\n}\n";
    let diag = the_only(src, RuleId::FunctionName);
    at(&diag, 3, 17);
    assert_eq!(
        diag.message,
        "Function name 'DoIt' does not match the pattern '^[a-z][a-zA-Z0-9]*$'"
    );
    assert_none(
        "package p {\npublic class C {\npublic function doIt():void {}\n}\n}\n",
        RuleId::FunctionName,
    );
    // A constructor is checked by class-name, not function-name —
    // even when the class name itself violates both patterns.
    assert_none(
        "package p {\npublic class widget {\npublic function widget():void {}\n}\n}\n",
        RuleId::FunctionName,
    );
    // Anonymous functions have no name to check.
    assert_none(
        "package p {\npublic class C {\npublic function f():void { var g = function():void {}; }\n}\n}\n",
        RuleId::FunctionName,
    );
    assert_default_off(src, RuleId::FunctionName);
}

#[test]
fn field_name_pattern_checks_class_fields_only() {
    let src = "package p {\npublic class C {\npublic var BadName:int;\n}\n}\n";
    let diag = the_only(src, RuleId::FieldName);
    at(&diag, 3, 12);
    assert_eq!(
        diag.message,
        "Field name 'BadName' does not match the pattern '^_?[a-z][a-zA-Z0-9]*$'"
    );
    // Leading underscore + lowercase, and plain lowercase, are clean.
    assert_none(
        "package p {\npublic class C {\nprivate var _x:int;\npublic var y:int;\n}\n}\n",
        RuleId::FieldName,
    );
    // Double underscore starts with a digit-class second char: the
    // Royale source pattern ^_?[a-z] rejects it.
    let diag = the_only(
        "package p {\npublic class C {\nprivate var __x:int;\n}\n}\n",
        RuleId::FieldName,
    );
    at(&diag, 3, 13);
    // Locals and package-level variables are not fields.
    assert_none(
        "package p {\npublic class C {\npublic function f():void { var BadName:int; }\n}\n}\n",
        RuleId::FieldName,
    );
    assert_none(
        "package p {\npublic var BadName:int;\n}\n",
        RuleId::FieldName,
    );
    assert_default_off(src, RuleId::FieldName);
}

#[test]
fn constant_name_pattern_checks_consts_in_any_scope() {
    let src = "package p {\npublic class C {\npublic static const maxSize:int = 1;\n}\n}\n";
    let diag = the_only(src, RuleId::ConstantName);
    at(&diag, 3, 21);
    assert_eq!(
        diag.message,
        "Constant name does not match the pattern '^[A-Z][A-Z0-9]*(_[A-Z0-9]+)*$'"
    );
    assert_none(
        "package p {\npublic class C {\npublic static const MAX_SIZE:int = 1;\n}\n}\n",
        RuleId::ConstantName,
    );
    // Local consts are checked too (Royale VariableID + isConst).
    let local =
        "package p {\npublic class C {\npublic function f():void { const bad:int = 1; }\n}\n}\n";
    let diag = the_only(local, RuleId::ConstantName);
    at(&diag, 3, 34);
    assert_default_off(src, RuleId::ConstantName);
}

#[test]
fn no_boolean_equality_flags_loose_bool_comparisons() {
    let diag = the_only("var b = x == true;\n", RuleId::NoBooleanEquality);
    at(&diag, 1, 14);
    assert_eq!(
        diag.message,
        "Must simplify statement to remove redundant comparison with true or false"
    );
    // Either side, != too; both-sides-bool flags twice (Royale
    // adds one problem per operand).
    assert_eq!(
        lint_only("var b = false != x;\n", RuleId::NoBooleanEquality).len(),
        1
    );
    assert_eq!(
        lint_only("var b = true == false;\n", RuleId::NoBooleanEquality).len(),
        2
    );
    // Strict equality and parenthesized operands are clean.
    assert_none("var b = x === true;\n", RuleId::NoBooleanEquality);
    assert_none("var b = (x) == (true);\n", RuleId::NoBooleanEquality);
    assert_none("var b = x == y;\n", RuleId::NoBooleanEquality);
    assert_default_off("var b = x == true;\n", RuleId::NoBooleanEquality);
}

#[test]
fn strict_equality_flags_loose_operators_at_the_token() {
    let diag = the_only("var b = x == y;\n", RuleId::StrictEquality);
    at(&diag, 1, 11);
    assert_eq!(diag.message, "Must use === instead of ==");
    let diag = the_only("var b = x != y;\n", RuleId::StrictEquality);
    at(&diag, 1, 11);
    assert_eq!(diag.message, "Must use !== instead of !=");
    assert_none("var b = x === y;\n", RuleId::StrictEquality);
    assert_none("var b = x !== y;\n", RuleId::StrictEquality);
    assert_default_off("var b = x == y;\n", RuleId::StrictEquality);
    assert_none("// @linter:off\nvar b = x == y;\n", RuleId::StrictEquality);
}

#[test]
fn switch_default_requires_a_default_clause() {
    let diag = the_only("switch (x) {\ncase 1:\nbreak;\n}\n", RuleId::SwitchDefault);
    at(&diag, 1, 1);
    assert_eq!(
        diag.message,
        "Missing 'default' clause in 'switch' statement"
    );
    assert_none(
        "switch (x) {\ncase 1:\nbreak;\ndefault:\nbreak;\n}\n",
        RuleId::SwitchDefault,
    );
    assert_default_off("switch (x) {\ncase 1:\nbreak;\n}\n", RuleId::SwitchDefault);
}

#[test]
fn no_void_operator_flags_void_expressions_only() {
    let diag = the_only("var b = void x;\n", RuleId::NoVoidOperator);
    at(&diag, 1, 9);
    assert_eq!(diag.message, "Must not use 'void' operator");
    // `void` as a return type is allowed.
    assert_none(
        "package p {\npublic class C {\npublic function f():void {}\n}\n}\n",
        RuleId::NoVoidOperator,
    );
    assert_default_off("var b = void x;\n", RuleId::NoVoidOperator);
}

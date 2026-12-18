//! Second non-default syntactic batch (FLEX-21 follow-up 2):
//! body/scope rules — positives with exact positions,
//! Royale-exclusion negatives, default-off guards, and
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

/// Default-off guard: no finding for `rule` under defaults.
fn assert_default_off(src: &str, rule: RuleId) {
    let diags = lint_all(src);
    assert!(
        diags.iter().all(|d| d.rule != Some(rule)),
        "{src:?} fired {rule:?} by default: {diags:?}"
    );
}

#[test]
fn empty_function_body_flags_empty_definitions_only() {
    let src = "package p {\npublic class C {\npublic function f():void {}\n}\n}\n";
    let diag = the_only(src, RuleId::EmptyFunctionBody);
    at(&diag, 3, 26);
    assert_eq!(diag.message, "Function body must not be empty");
    // Constructors are exempt (checked by missing-constructor-super).
    assert_none(
        "package p {\npublic class C {\npublic function C() {}\n}\n}\n",
        RuleId::EmptyFunctionBody,
    );
    // A comment inside the body counts as content (Royale
    // getCommentsInside test).
    assert_none(
        "package p {\npublic class C {\npublic function f():void { /* later */ }\n}\n}\n",
        RuleId::EmptyFunctionBody,
    );
    assert_none(
        "package p {\npublic class C {\npublic function f():void { x = 1; }\n}\n}\n",
        RuleId::EmptyFunctionBody,
    );
    // Getters are function definitions too.
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\npublic function get x():int {}\n}\n}\n",
            RuleId::EmptyFunctionBody
        )
        .len(),
        1
    );
    assert_default_off(src, RuleId::EmptyFunctionBody);
    assert_none(
        "// @linter:off\npackage p {\npublic class C {\npublic function f():void {}\n}\n}\n",
        RuleId::EmptyFunctionBody,
    );
}

#[test]
fn empty_nested_block_flags_nested_empty_blocks_only() {
    let src = "package p {\npublic class C {\npublic function f():void {\nif (x) {}\n}\n}\n}\n";
    let diag = the_only(src, RuleId::EmptyNestedBlock);
    at(&diag, 4, 8);
    assert_eq!(diag.message, "Block must not be empty");
    // While-body and case-body blocks are nested too.
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\npublic function f():void {\nwhile (x) {}\n}\n}\n}\n",
            RuleId::EmptyNestedBlock
        )
        .len(),
        1
    );
    // Function/class/package bodies are exempt (their parents are
    // Function/Type/Package nodes in Royale).
    assert_none(
        "package p {\npublic class C {\npublic function f():void {}\n}\n}\n",
        RuleId::EmptyNestedBlock,
    );
    assert_none(
        "package p {\npublic class C {}\n}\n",
        RuleId::EmptyNestedBlock,
    );
    // A bare block directly in a function body is not nested
    // (its parent is the function node); one inside it is.
    assert_none(
        "package p {\npublic class C {\npublic function f():void { {} }\n}\n}\n",
        RuleId::EmptyNestedBlock,
    );
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\npublic function f():void { { {} } }\n}\n}\n",
            RuleId::EmptyNestedBlock
        )
        .len(),
        1
    );
    // Comment-only blocks are not empty.
    assert_none(
        "package p {\npublic class C {\npublic function f():void {\nif (x) { /* later */ }\n}\n}\n}\n",
        RuleId::EmptyNestedBlock,
    );
    assert_default_off(src, RuleId::EmptyNestedBlock);
}

#[test]
fn no_any_type_flags_star_annotations() {
    let diag = the_only("var x:*;\n", RuleId::NoAnyType);
    at(&diag, 1, 7);
    assert_eq!(diag.message, "Must not use the * type for variable 'x'");
    let diag = the_only("function f(p:*):void {}\n", RuleId::NoAnyType);
    at(&diag, 1, 14);
    assert_eq!(
        diag.message,
        "Must not use the * type for function parameter 'p'"
    );
    let diag = the_only("function f():* { return 1; }\n", RuleId::NoAnyType);
    at(&diag, 1, 14);
    assert_eq!(
        diag.message,
        "Must not use the * type for function return type"
    );
    // Typed and untyped (missing-type's domain) are clean here.
    assert_none("var x:int;\n", RuleId::NoAnyType);
    assert_none("var x;\n", RuleId::NoAnyType);
    // Closures are function objects, not FunctionID nodes.
    assert_none("var g = function(p:*):void {};\n", RuleId::NoAnyType);
    assert_default_off("var x:*;\n", RuleId::NoAnyType);
}

#[test]
fn missing_type_flags_unannotated_declarations() {
    let diag = the_only("var x;\n", RuleId::MissingType);
    at(&diag, 1, 5);
    assert_eq!(diag.message, "Missing type for variable 'x'");
    let diag = the_only("function f(p):void {}\n", RuleId::MissingType);
    at(&diag, 1, 12);
    assert_eq!(diag.message, "Missing type for function parameter 'p'");
    let src = "package p {\npublic class C {\npublic function f() {}\n}\n}\n";
    let diag = the_only(src, RuleId::MissingType);
    at(&diag, 3, 8);
    assert_eq!(diag.message, "Missing function return type");
    // Constructors skip the return check; rest params are exempt;
    // an explicit `*` counts as a type.
    assert_none(
        "package p {\npublic class C {\npublic function C() {}\n}\n}\n",
        RuleId::MissingType,
    );
    assert_none("function f(...r):void {}\n", RuleId::MissingType);
    assert_none("var x:*;\n", RuleId::MissingType);
    assert_none("var x:int;\n", RuleId::MissingType);
    // Closure parameters are not checked (function objects),
    // but the untyped variable holding the closure is.
    let diags = lint_only("var g = function(p) {};\n", RuleId::MissingType);
    assert_eq!(diags.len(), 1, "{diags:?}");
    assert_eq!(diags[0].message, "Missing type for variable 'g'");
    assert_default_off("var x;\n", RuleId::MissingType);
}

#[test]
fn no_dynamic_class_flags_dynamic_modifier() {
    let src = "package p {\npublic dynamic class C {}\n}\n";
    let diag = the_only(src, RuleId::NoDynamicClass);
    at(&diag, 2, 16);
    assert_eq!(diag.message, "Class 'C' must not be dynamic");
    assert_none(
        "package p {\npublic class C {}\n}\n",
        RuleId::NoDynamicClass,
    );
    assert_default_off(src, RuleId::NoDynamicClass);
}

#[test]
fn static_constants_flags_non_static_class_consts() {
    let src = "package p {\npublic class C {\npublic const X:int = 1;\n}\n}\n";
    let diag = the_only(src, RuleId::StaticConstants);
    at(&diag, 3, 14);
    assert_eq!(diag.message, "Constant must be static");
    assert_none(
        "package p {\npublic class C {\npublic static const X:int = 1;\n}\n}\n",
        RuleId::StaticConstants,
    );
    // Locals and package-level consts are out of scope.
    assert_none(
        "package p {\npublic class C {\npublic function f():void { const X:int = 1; }\n}\n}\n",
        RuleId::StaticConstants,
    );
    assert_none(
        "package p {\npublic const X:int = 1;\n}\n",
        RuleId::StaticConstants,
    );
    assert_none(
        "package p {\npublic class C {\npublic var x:int;\n}\n}\n",
        RuleId::StaticConstants,
    );
    assert_default_off(src, RuleId::StaticConstants);
}

#[test]
fn missing_constructor_super_flags_ctors_without_super_call() {
    let src = "package p {\npublic class C {\npublic function C() { var x:int = 1; }\n}\n}\n";
    let diag = the_only(src, RuleId::MissingConstructorSuper);
    at(&diag, 3, 17);
    assert_eq!(
        diag.message,
        "Constructor 'C' does not include 'super()' call"
    );
    assert_none(
        "package p {\npublic class C {\npublic function C() { super(); }\n}\n}\n",
        RuleId::MissingConstructorSuper,
    );
    // A member call super.foo() is not the super() call Royale seeks.
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\npublic function C() { super.init(); }\n}\n}\n",
            RuleId::MissingConstructorSuper
        )
        .len(),
        1
    );
    // No explicit constructor: nothing to check.
    assert_none(
        "package p {\npublic class C {\npublic var x:int;\n}\n}\n",
        RuleId::MissingConstructorSuper,
    );
    // A super() inside a nested closure counts (Royale recurses
    // the whole scoped subtree; the token scan mirrors that).
    assert_none(
        "package p {\npublic class C {\npublic function C() { var f = function():void { super(); }; }\n}\n}\n",
        RuleId::MissingConstructorSuper,
    );
    assert_default_off(src, RuleId::MissingConstructorSuper);
}

#[test]
fn override_super_flags_passthrough_overrides() {
    let src =
        "package p {\npublic class C {\npublic override function f():void { super.f(); }\n}\n}\n";
    let diag = the_only(src, RuleId::OverrideSuper);
    at(&diag, 3, 26);
    assert_eq!(
        diag.message,
        "Method override 'f' must contain more than call to 'super.f'"
    );
    // More than the super call: clean. Different super target:
    // clean (Royale requires the same function name).
    assert_none(
        "package p {\npublic class C {\npublic override function f():void { super.f(); x = 1; }\n}\n}\n",
        RuleId::OverrideSuper,
    );
    assert_none(
        "package p {\npublic class C {\npublic override function f():void { super.g(); }\n}\n}\n",
        RuleId::OverrideSuper,
    );
    // Without `override`, a lone super call is fine.
    assert_none(
        "package p {\npublic class C {\npublic function f():void { super.f(); }\n}\n}\n",
        RuleId::OverrideSuper,
    );
    assert_default_off(src, RuleId::OverrideSuper);
}

#[test]
fn vars_on_top_flags_vars_after_statements() {
    let src = "package p {\npublic class C {\npublic function f():void {\nx = 1;\nvar y:int = 2;\n}\n}\n}\n";
    let diag = the_only(src, RuleId::VarsOnTop);
    at(&diag, 5, 5);
    assert_eq!(
        diag.message,
        "Variable name 'y' must be declared at the top of this function"
    );
    // Vars at the top (and consecutive vars) are clean.
    assert_none(
        "package p {\npublic class C {\npublic function f():void {\nvar y:int = 2;\nvar z:int = 3;\n}\n}\n}\n",
        RuleId::VarsOnTop,
    );
    // Vars inside a nested block count (the block is a
    // non-variable node; Royale recurses with after=true).
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\npublic function f():void { { var y:int = 2; } }\n}\n}\n",
            RuleId::VarsOnTop
        )
        .len(),
        1
    );
    // For-init vars after a statement are flagged too.
    assert_eq!(
        lint_only(
            "package p {\npublic class C {\npublic function f():void {\nx = 1;\nfor (var i:int = 0; i < 1; i++) {}\n}\n}\n}\n",
            RuleId::VarsOnTop
        )
        .len(),
        1
    );
    assert_default_off(src, RuleId::VarsOnTop);
    assert_none(
        "// @linter:off\npackage p {\npublic class C {\npublic function f():void {\nx = 1;\nvar y:int = 2;\n}\n}\n}\n",
        RuleId::VarsOnTop,
    );
}

#[test]
fn missing_namespace_flags_undecorated_declarations() {
    let diag = the_only("package p {\nclass C {}\n}\n", RuleId::MissingNamespace);
    at(&diag, 2, 1);
    assert_eq!(diag.message, "Missing namespace on class 'C'");
    let diag = the_only(
        "package p {\ninterface IC {}\n}\n",
        RuleId::MissingNamespace,
    );
    assert_eq!(diag.message, "Missing namespace on interface 'IC'");
    let diag = the_only(
        "package p {\npublic class C {\nfunction f():void {}\n}\n}\n",
        RuleId::MissingNamespace,
    );
    at(&diag, 3, 1);
    assert_eq!(diag.message, "Missing namespace on method 'f'");
    let diag = the_only(
        "package p {\npublic class C {\nvar x:int;\n}\n}\n",
        RuleId::MissingNamespace,
    );
    at(&diag, 3, 1);
    assert_eq!(diag.message, "Missing namespace on field 'x'");
    let diag = the_only(
        "package p {\nfunction f():void {}\n}\n",
        RuleId::MissingNamespace,
    );
    assert_eq!(diag.message, "Missing namespace on package function 'p:f'");
    let diag = the_only("package p {\nvar x:int;\n}\n", RuleId::MissingNamespace);
    assert_eq!(diag.message, "Missing namespace on package variable 'p:x'");
    // Any namespace decoration (internal, public, …) satisfies it;
    // locals are out of scope.
    assert_none(
        "package p {\npublic class C {\ninternal var x:int;\npublic function f():void { var y:int; }\n}\n}\n",
        RuleId::MissingNamespace,
    );
    assert_none(
        "package p {\ninternal class C {}\n}\n",
        RuleId::MissingNamespace,
    );
    assert_default_off("package p {\nclass C {}\n}\n", RuleId::MissingNamespace);
}

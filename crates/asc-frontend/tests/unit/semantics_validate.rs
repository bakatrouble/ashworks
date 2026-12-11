//! Regression tests for the C2 semantic checks (`semantics::validate`):
//! argument counts, bad metadata, private access, override mismatches,
//! unimplemented interface methods and duplicate definitions.

use asc_frontend::semantics::validate::{check_sources, CheckDiagnostic};

fn run(files: &[(&str, &str)]) -> Vec<CheckDiagnostic> {
    check_sources(files)
}

fn bodies(diags: &[CheckDiagnostic]) -> Vec<String> {
    diags.iter().map(|d| d.body.clone()).collect()
}

const ARITY_LIB: &str = "package {\npublic class Arity100 {\npublic static function two(a:int, b:int):int { return a + b; }\n}\n}\n";

const ARITY_MAIN: &str = "package {\nimport flash.display.Sprite;\npublic class As3iargcount00 extends Sprite {\npublic function As3iargcount00() {\nvar r:int = Arity100.two(1);\ntrace(r);\n}\n}\n}\n";

#[test]
fn arity_static_too_few_reports_expected_count() {
    let diags = run(&[("Arity100.as", ARITY_LIB), ("Main.as", ARITY_MAIN)]);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(diags[0].body, "Incorrect number of arguments.  Expected 2.");
    assert_eq!((diags[0].line, diags[0].col), (5, 26));
    assert_eq!(diags[0].path, "Main.as");
}

#[test]
fn arity_correct_count_stays_silent() {
    let main = ARITY_MAIN.replace("two(1)", "two(1, 2)");
    let diags = run(&[("Arity100.as", ARITY_LIB), ("Main.as", main.as_str())]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

const BAD_META: &str = "package {\nimport flash.display.Sprite;\npublic class M extends Sprite {\npublic function M() {\n[123]\ntrace(1);\n}\n}\n}\n";

#[test]
fn bad_metadata_reports_invalid() {
    let diags = run(&[("M.as", BAD_META)]);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(diags[0].body, "Invalid metadata.");
    assert_eq!((diags[0].line, diags[0].col), (5, 2));
}

#[test]
fn array_statement_is_not_metadata() {
    let src = "package {\npublic class M {\npublic function f():void {\nvar a:Array = [1, 2, 3];\ntrace(a);\n}\n}\n}\n";
    let diags = run(&[("M.as", src)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

#[test]
fn valid_metadata_stays_silent() {
    let src =
        "package {\n[SWF(width=\"100\")]\npublic class M {\n[Bindable]\npublic var x:int;\n}\n}\n";
    let diags = run(&[("M.as", src)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

const DUP_LIB: &str = "package {\npublic class Dup100 {\npublic function m():void {}\npublic function m():void {}\n}\n}\n";

#[test]
fn duplicate_method_reports_second_definition() {
    let diags = run(&[("Dup100.as", DUP_LIB)]);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(diags[0].body, "Duplicate function definition.");
    assert_eq!((diags[0].line, diags[0].col), (4, 17));
}

#[test]
fn getter_setter_pair_is_not_a_duplicate() {
    let src = "package {\npublic class P {\npublic function get v():int { return 1; }\npublic function set v(x:int):void {}\n}\n}\n";
    let diags = run(&[("P.as", src)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

const PRIV_LIB: &str = "package {\npublic class Priv100 {\nprivate var s:int = 1;\n}\n}\n";
const PRIV_MAIN: &str = "package {\nimport flash.display.Sprite;\npublic class M extends Sprite {\npublic function M() {\nvar p:Priv100 = new Priv100();\nvar x:int = p.s;\ntrace(x);\n}\n}\n}\n";

#[test]
fn private_access_through_typed_reference_reports() {
    let diags = run(&[("Priv100.as", PRIV_LIB), ("M.as", PRIV_MAIN)]);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(
        diags[0].body,
        "Attempted access of inaccessible property s through a reference with static type Priv100."
    );
    assert_eq!((diags[0].line, diags[0].col), (6, 15));
}

#[test]
fn private_access_inside_defining_class_stays_silent() {
    let src = "package {\npublic class Priv100 {\nprivate var s:int = 1;\npublic function f():int { return this.s; }\n}\n}\n";
    let diags = run(&[("Priv100.as", src)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

const BASE: &str = "package {\npublic class B100 {\npublic function f(a:int):void {}\n}\n}\n";
const SUB_OK: &str = "package {\npublic class S100 extends B100 {\noverride public function f(a:int):void {}\n}\n}\n";
const SUB_MISSING: &str = "package {\npublic class Sub100 extends Base100 {\noverride public function g():void {}\n}\n}\n";
const BASE2: &str = "package {\npublic class Base100 {\npublic function f():void {}\n}\n}\n";
const SUB_SIG: &str = "package {\npublic class S100 extends B100 {\noverride public function f(a:String):void {}\n}\n}\n";
const FINAL_BASE: &str =
    "package {\npublic class F100 {\npublic final function f():void {}\n}\n}\n";
const FINAL_SUB: &str =
    "package {\npublic class G100 extends F100 {\noverride public function f():void {}\n}\n}\n";

#[test]
fn override_mismatch_classes() {
    let diags = run(&[("Base100.as", BASE2), ("Sub100.as", SUB_MISSING)]);
    assert_eq!(
        bodies(&diags),
        ["Method marked override must override another method."]
    );
    assert_eq!((diags[0].line, diags[0].col), (3, 26));

    let diags = run(&[("B100.as", BASE), ("S100.as", SUB_SIG)]);
    assert_eq!(bodies(&diags), ["Incompatible override."]);
    assert_eq!((diags[0].line, diags[0].col), (3, 26));

    let diags = run(&[("F100.as", FINAL_BASE), ("G100.as", FINAL_SUB)]);
    assert_eq!(bodies(&diags), ["Cannot redefine a final method."]);
    assert_eq!((diags[0].line, diags[0].col), (3, 26));

    let diags = run(&[("B100.as", BASE), ("S100.as", SUB_OK)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

const IFACE: &str =
    "package {\npublic interface I100 {\nfunction a():void;\nfunction b():void;\n}\n}\n";
const IMPL: &str =
    "package {\npublic class C100 implements I100 {\npublic function a():void {}\n}\n}\n";
const IMPL_FULL: &str = "package {\npublic class C100 implements I100 {\npublic function a():void {}\npublic function b():void {}\n}\n}\n";

#[test]
fn interface_missing_method_reports_class_name_site() {
    let diags = run(&[("I100.as", IFACE), ("C100.as", IMPL)]);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(
        diags[0].body,
        "Interface method b in namespace I100 not implemented by class C100."
    );
    assert_eq!((diags[0].line, diags[0].col), (2, 14));

    let diags = run(&[("I100.as", IFACE), ("C100.as", IMPL_FULL)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

#[test]
fn unknown_base_and_unknown_callee_stay_silent() {
    let src = "package {\nimport flash.display.Sprite;\npublic class M extends Sprite {\npublic function M() {\nfoo(1, 2, 3);\nvar p:Nope = new Nope();\ntrace(p.q);\n}\n}\n}\n";
    let diags = run(&[("M.as", src)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

#[test]
fn reference_line_shape_matches_fingerprint() {
    let diags = run(&[("Arity100.as", ARITY_LIB), ("Main.as", ARITY_MAIN)]);
    assert_eq!(diags.len(), 1);
    assert_eq!(
        diags[0].to_reference_line(),
        "Main.as(5): col: 26 Error: Incorrect number of arguments.  Expected 2.\n\nvar r:int = Arity100.two(1);\n                         ^"
    );
}

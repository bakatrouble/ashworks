//! Regression tests for the C2 semantic checks (`semantics::validate`):
//! argument counts, bad metadata, private access, override mismatches,
//! unimplemented interface methods and duplicate definitions.

use ash_asc_semantics::semantics::validate::{
    CheckDiagnostic, DiagKind, check_sources, check_sources_both,
};

fn run(files: &[(&str, &str)]) -> Vec<CheckDiagnostic> {
    check_sources(files, true)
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
fn arity_errors_suppressed_off_strict() {
    // `-strict=false` (`useStaticSemantics()` off): arity errors are
    // suppressed alongside implicit-coercion errors (probed against
    // the reference, which exits 0).
    let diags = check_sources(
        &[("Arity100.as", ARITY_LIB), ("Main.as", ARITY_MAIN)],
        false,
    );
    assert!(diags.is_empty(), "got: {diags:?}");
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

const JUMP_OUT: &str =
    "package {\npublic class M {\npublic function f():void {\nbreak;\ncontinue;\n}\n}\n}\n";

#[test]
fn break_continue_outside_loop_report_target_not_found() {
    // Reference `Target of break/continue statement was not found.` at the
    // keyword end (`break;` → col 6, `continue;` → col 9).
    let diags = run(&[("M.as", JUMP_OUT)]);
    assert_eq!(
        bodies(&diags),
        [
            "Target of break statement was not found.",
            "Target of continue statement was not found."
        ],
        "got: {diags:?}"
    );
    assert_eq!((diags[0].line, diags[0].col), (4, 6));
    assert_eq!((diags[1].line, diags[1].col), (5, 9));
}

#[test]
fn jumps_inside_loops_switches_and_labels_stay_silent() {
    let src = "package {\npublic class M {\npublic function f():void {\nwhile (true) { if (true) { break; } }\nlabel1: for (var i:int = 0; i < 2; i++) { continue label1; }\nswitch (1) { case 1: break; }\n}\n}\n}\n";
    let diags = run(&[("M.as", src)]);
    assert!(diags.is_empty(), "got: {diags:?}");
}

#[test]
fn jump_to_unknown_label_reports_target_not_found() {
    let src = "package {\npublic class M {\npublic function f():void {\nwhile (true) { break nowhere; }\n}\n}\n}\n";
    let diags = run(&[("M.as", src)]);
    assert_eq!(
        bodies(&diags),
        ["Target of break statement was not found."],
        "got: {diags:?}"
    );
}

const FNVAL: &str = "package {\npublic class M {\npublic function go():void {}\npublic function f():void {\ngo;\n}\n}\n}\n";

#[test]
fn bare_function_reference_warns_function_value() {
    // `mu-lint-gym` shape: a bare method reference in statement position
    // is a `LintEvaluator` warning, not an error.
    let (errs, warns) = check_sources_both(&[("M.as", FNVAL)], true);
    assert!(errs.is_empty(), "got: {errs:?}");
    assert_eq!(warns.len(), 1, "got: {warns:?}");
    assert_eq!(warns[0].kind, DiagKind::LintWarning);
    assert_eq!(
        warns[0].body,
        "Function value used where type void was expected.  Possibly the parentheses () are missing after this function reference."
    );
    assert_eq!((warns[0].line, warns[0].col), (5, 1));
    assert!(
        warns[0]
            .to_reference_line()
            .starts_with("M.as(5): col: 1 Warning: Function value used"),
        "got: {}",
        warns[0].to_reference_line()
    );
    // Actually calling the method stays silent.
    let called = FNVAL.replace("go;\n", "go();\n");
    let (errs, warns) = check_sources_both(&[("M.as", called.as_str())], true);
    assert!(errs.is_empty() && warns.is_empty(), "{errs:?} {warns:?}");
}

const CIRC_A: &str = "package {\npublic class CircA extends CircB {\n}\n}\n";
const CIRC_B: &str = "package {\npublic class CircB extends CircA {\n}\n}\n";

#[test]
fn circular_inheritance_reports_file_level_per_class() {
    let diags = run(&[("CircA.as", CIRC_A), ("CircB.as", CIRC_B)]);
    assert_eq!(diags.len(), 2, "got: {diags:?}");
    for diag in &diags {
        assert_eq!(diag.body, "The definition is in circular inheritance.");
        assert_eq!(diag.kind, DiagKind::FileError);
    }
    assert_eq!(
        diags[0].to_reference_line(),
        "CircA.as: Error: The definition is in circular inheritance.\n"
    );
}

const SAME_NAME_BASE: &str = "package obj {\npublic class MenuButton extends Object {\n}\n}\n";
const SAME_NAME_DERIVED: &str =
    "package {\nimport obj.MenuButton;\npublic class MenuButton extends obj.MenuButton {\n}\n}\n";

#[test]
fn same_simple_name_in_other_package_is_not_circular() {
    // Default-package `MenuButton` extending `obj.MenuButton`:
    // same simple name, distinct definitions — no cycle.
    let diags = run(&[
        ("MenuButton.as", SAME_NAME_DERIVED),
        ("obj/MenuButton.as", SAME_NAME_BASE),
    ]);
    let circular: Vec<_> = diags
        .iter()
        .filter(|d| d.body.contains("circular inheritance"))
        .collect();
    assert!(circular.is_empty(), "got: {diags:?}");
}

const FINAL_CLASS_BASE: &str = "package {\npublic final class F100 {\n}\n}\n";
const FINAL_CLASS_SUB: &str = "package {\npublic class G100 extends F100 {\n}\n}\n";

#[test]
fn final_base_class_reports_at_base_name() {
    let diags = run(&[("F100.as", FINAL_CLASS_BASE), ("G100.as", FINAL_CLASS_SUB)]);
    assert_eq!(bodies(&diags), ["Base class is final."], "got: {diags:?}");
    assert_eq!((diags[0].line, diags[0].col), (2, 27));
    assert_eq!(diags[0].path, "G100.as");
}

const IFACE_NEW: &str = "package {\npublic interface I100 {\nfunction a():void;\n}\n}\n";
const NEW_IFACE_MAIN: &str = "package {\npublic class C100 implements I100 {\npublic function a():void {}\npublic function f():void {\nvar x:I100 = new I100();\n}\n}\n}\n";

#[test]
fn new_on_interface_reports_cannot_instantiate() {
    let diags = run(&[("I100.as", IFACE_NEW), ("C100.as", NEW_IFACE_MAIN)]);
    assert_eq!(diags.len(), 1, "got: {diags:?}");
    assert_eq!(
        diags[0].body,
        "Interfaces cannot be instantiated with the new operator."
    );
    assert_eq!((diags[0].line, diags[0].col), (5, 18));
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

//! Semantics: function/getter/setter override matrix against
//! inherited traits (FLEX-30 gram2) — access/kind/final/not-marked/
//! not-found FlowAnalyzer checks (`FlowAnalyzer.java:3742-3916`),
//! signature + accessor-pair ConstantEvaluator tails
//! (`ConstantEvaluator.java:2696-2717`, `:2785-2791`, `:2928-2951`),
//! var attribute shapes (`:3036-3049`, `:3192-3203`), and the
//! validate-path mirrors (`validate/checks.rs`).

use asc_frontend::parser::parse;
use asc_frontend::semantics::{Resolution, Resolver, Severity};

fn resolve_files(files: &[(&str, &str)]) -> Resolution {
    let mut resolver = Resolver::new();
    for (path, src) in files {
        let program = parse(src).expect("fixture parses");
        resolver.add_source(path, &program);
    }
    resolver.finish()
}

fn error_messages(resolution: &Resolution) -> Vec<String> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            d.message
                .split(" [at ")
                .next()
                .unwrap_or(&d.message)
                .to_string()
        })
        .collect()
}

/// Base/Sub single-line member shapes (reference probe matrix).
fn mf(base: &str, sub: &str) -> Vec<String> {
    let b = format!("package {{\npublic class Base {{ {base} }}\n}}\n");
    let t = format!("package {{\npublic class Test extends Base {{ {sub} }}\n}}\n");
    let resolution = resolve_files(&[("Base.as", &b), ("Test.as", &t)]);
    error_messages(&resolution)
}

const INC: &str = "Incompatible override.";
const NOT_MARKED: &str = "Overriding a function that is not marked for override.";
const NOT_FOUND: &str = "Method marked override must override another method.";
const FINAL_METHOD: &str = "Cannot redefine a final method.";
const FINAL_ACCESSOR: &str = "Cannot override a final accessor.";
const ACCESSOR_TYPES: &str = "Accessor types must match.";
const DUP_FN: &str = "Duplicate function definition.";

fn owned(v: &[&str]) -> Vec<String> {
    v.iter().map(ToString::to_string).collect()
}

#[test]
fn fn_fn_unmarked_and_marked() {
    assert_eq!(
        mf("public function x():void {}", "public function x():void {}"),
        owned(&[NOT_MARKED])
    );
    assert_eq!(
        mf(
            "public function x():void {}",
            "override public function x():void {}"
        ),
        owned(&[])
    );
}

#[test]
fn getter_getter_and_setter_setter_unmarked() {
    assert_eq!(
        mf(
            "public function get x():int { return 0; }",
            "public function get x():int { return 0; }"
        ),
        owned(&[NOT_MARKED])
    );
    assert_eq!(
        mf(
            "public function set x(v:int):void {}",
            "public function set x(v:int):void {}"
        ),
        owned(&[NOT_MARKED])
    );
}

#[test]
fn method_accessor_kind_crossings() {
    // Getter against a method trait: kind mismatch then not-marked.
    assert_eq!(
        mf(
            "public function x():void {}",
            "public function get x():int { return 0; }"
        ),
        owned(&[INC, NOT_MARKED])
    );
    // Plain method against a getter trait: same pair.
    assert_eq!(
        mf(
            "public function get x():int { return 0; }",
            "public function x():void {}"
        ),
        owned(&[INC, NOT_MARKED])
    );
    // Plain method against a getter+setter pair.
    assert_eq!(
        mf(
            "public function get x():int { return 0; } public function set x(v:int):void {}",
            "public function x():void {}"
        ),
        owned(&[INC, NOT_MARKED])
    );
}

#[test]
fn cross_accessor_searches_are_invisible() {
    // Setter-only base: a getter def searches GET, finds nothing.
    assert_eq!(
        mf(
            "public function set x(v:int):void {}",
            "public function get x():int { return 0; }"
        ),
        owned(&[])
    );
    // Getter-only base with matching pair types: setter def is clean.
    assert_eq!(
        mf(
            "public function get x():int { return 0; }",
            "public function set x(v:int):void {}"
        ),
        owned(&[])
    );
}

#[test]
fn accessor_pair_type_agreement_against_inherited_traits() {
    // Method trait pairs as the Function type: any setter parameter
    // except `Function` mismatches (`ConstantEvaluator.java:2703-2717`).
    assert_eq!(
        mf(
            "public function x():void {}",
            "public function set x(v:int):void {}"
        ),
        owned(&[ACCESSOR_TYPES])
    );
    assert_eq!(
        mf(
            "public function get x():int { return 0; }",
            "public function set x(v:String):void {}"
        ),
        owned(&[ACCESSOR_TYPES])
    );
    assert_eq!(
        mf(
            "public function set x(v:int):void {}",
            "public function get x():String { return \"\"; }"
        ),
        owned(&[ACCESSOR_TYPES])
    );
}

#[test]
fn final_method_and_accessor_matrix() {
    assert_eq!(
        mf(
            "public final function x():void {}",
            "public function x():void {}"
        ),
        owned(&[FINAL_METHOD, NOT_MARKED])
    );
    assert_eq!(
        mf(
            "public final function get x():int { return 0; }",
            "override public function get x():int { return 0; }"
        ),
        owned(&[FINAL_ACCESSOR])
    );
    assert_eq!(
        mf(
            "public final function x():void {}",
            "public function get x():int { return 0; }"
        ),
        owned(&[INC, FINAL_ACCESSOR, NOT_MARKED])
    );
    // Final pair: overriding the setter only hits the setter slot.
    assert_eq!(
        mf(
            "public final function get x():int { return 0; } public final function set x(v:int):void {}",
            "override public function set x(v:int):void {}"
        ),
        owned(&[FINAL_ACCESSOR])
    );
}

#[test]
fn access_matrix() {
    // Protected base, public sub: accessibility then not-marked.
    assert_eq!(
        mf(
            "protected function x():void {}",
            "public function x():void {}"
        ),
        owned(&[INC, NOT_MARKED])
    );
    // Public base, protected sub, marked: accessibility only.
    assert_eq!(
        mf(
            "public function x():void {}",
            "override protected function x():void {}"
        ),
        owned(&[INC])
    );
    // Protected/protected is exempt from the containment check.
    assert_eq!(
        mf(
            "protected function x():void {}",
            "protected function x():void {}"
        ),
        owned(&[NOT_MARKED])
    );
    assert_eq!(
        mf(
            "protected function x():void {}",
            "override protected function x():void {}"
        ),
        owned(&[])
    );
    // Internal base (same package), public sub.
    assert_eq!(
        mf("function x():void {}", "public function x():void {}"),
        owned(&[INC, NOT_MARKED])
    );
}

#[test]
fn override_not_found_shapes() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test { override public function x():void {} }\n}\n",
    )]);
    assert_eq!(error_messages(&resolution), owned(&[NOT_FOUND]));
    // Marked setter against a getter-only base: SET search misses.
    assert_eq!(
        mf(
            "public function get x():int { return 0; }",
            "override public function set x(v:int):void {}"
        ),
        owned(&[NOT_FOUND])
    );
}

#[test]
fn signature_mismatch_marked_overrides() {
    assert_eq!(
        mf(
            "public function x(a:int):void {}",
            "override public function x(a:String):void {}"
        ),
        owned(&[INC])
    );
    assert_eq!(
        mf(
            "public function x():int { return 0; }",
            "override public function x():String { return \"\"; }"
        ),
        owned(&[INC])
    );
    assert_eq!(
        mf(
            "public function x(a:int):void {}",
            "override public function x(a:int = 1):void {}"
        ),
        owned(&[INC])
    );
    assert_eq!(
        mf(
            "public function set x(v:int):void {}",
            "override public function set x(v:String):void {}"
        ),
        owned(&[INC])
    );
    // Unmarked signature mismatch: Flow not-marked only (analyze4 gated).
    assert_eq!(
        mf(
            "public function x(a:int):void {}",
            "public function x(a:String):void {}"
        ),
        owned(&[NOT_MARKED])
    );
}

#[test]
fn own_getter_then_plain_method_is_incompatible_duplicate() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test { public function get x():int { return 0; } public function x():void {} }\n}\n",
    )]);
    assert_eq!(
        error_messages(&resolution),
        owned(&[INC, DUP_FN]),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn duplicate_plain_method_reported_once() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test { public function x():void {} public function x():void {} }\n}\n",
    )]);
    assert_eq!(error_messages(&resolution), owned(&[DUP_FN]));
}

#[test]
fn var_attribute_shapes() {
    let fin = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test { public final var x:int; }\n}\n",
    )]);
    assert_eq!(
        error_messages(&fin),
        owned(&["The attribute final can only be used on a method defined in a class."])
    );
    let virt = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test { public virtual var x:int; }\n}\n",
    )]);
    assert_eq!(
        error_messages(&virt),
        owned(&["Virtual variables are not supported."])
    );
    let ovr = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test { public override var x:int; }\n}\n",
    )]);
    assert_eq!(
        error_messages(&ovr),
        owned(&["The override attribute can only be used on a method defined in a class."])
    );
    // Local var final attr errors at the binding (`:3043` any scope).
    let local = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test { public function g():void { final var x:int; } }\n}\n",
    )]);
    assert_eq!(
        error_messages(&local),
        owned(&["The attribute final can only be used on a method defined in a class."])
    );
}

#[test]
fn multi_level_protected_override_is_exempt() {
    // `ObjectValue.hasNames` replaces the protected search qualifier
    // per base level and stops at the first protected match
    // (`ObjectValue.java:437-465`), so a protected override of a
    // protected trait stays a single-entry protected match
    // (`FlowAnalyzer.java:3780-3788`) at any chain depth. Reference
    // (mxmlc 4.16.1) accepts the 3-level chain; skins overriding
    // `updateDisplayList` several framework levels down rely on it.
    let resolution = resolve_files(&[
        (
            "A.as",
            "package {\npublic class A { protected function x():void {} }\n}\n",
        ),
        (
            "B.as",
            "package {\npublic class B extends A { override protected function x():void {} }\n}\n",
        ),
        (
            "C.as",
            "package {\npublic class C extends B { override protected function x():void {} }\n}\n",
        ),
    ]);
    assert_eq!(error_messages(&resolution), owned(&[]));
}

//! Semantics: duplicate-definition diagnostics at package/class level
//! (conflicts, duplicate class/interface/function/namespace definitions).

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolution, Resolver};

fn resolve_one(src: &str) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.finish()
}

fn messages(resolution: &Resolution) -> Vec<(String, u32, u32)> {
    resolution
        .diagnostics
        .iter()
        .map(|d| (d.message.clone(), d.span.line, d.span.column))
        .collect()
}

#[test]
fn dup_var_at_package_level_conflicts() {
    // Package-level `var` repeats are the reference's conflict error,
    // not the duplicate-variable warning (function locals keep that).
    let resolution = resolve_one("package {\nvar dupE1:int;\nvar dupE1:int;\n}\n");
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![
            (
                "var 'dupE1' will be scoped to the default namespace: : internal.  It will not be visible outside of this package.".to_string(),
                2,
                5
            ),
            (
                "var 'dupE1' will be scoped to the default namespace: : internal.  It will not be visible outside of this package.".to_string(),
                3,
                5
            ),
            (
                "A conflict exists with definition dupE1 in namespace internal. [at 3:5]".to_string(),
                3,
                5
            ),
        ],
        "{all:?}"
    );
}

#[test]
fn dup_interface_over_class_cascades() {
    // Class-then-interface same name: duplicate interface plus the
    // reference's two FA slot internal errors at the same span.
    let resolution = resolve_one(
        "package {\npublic class Dup2 { public function Dup2() {} }\ninterface Dup2 { function f():void; }\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![
            (
                "Duplicate interface definition: Dup2. [at 3:11]".to_string(),
                3,
                11
            ),
            (
                "internal error in FA::InterfaceDefinitionNode has no slot [at 3:11]".to_string(),
                3,
                11
            ),
            (
                "internal error in FA::InterfaceDefinitionNode has no slot [at 3:11]".to_string(),
                3,
                11
            ),
        ],
        "{all:?}"
    );
}

#[test]
fn dup_class_over_var_errors_at_class_name() {
    let resolution = resolve_one(
        "package {\nvar Dup4:int;\npublic class Dup4 { public function Dup4() {} }\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![
            (
                "var 'Dup4' will be scoped to the default namespace: : internal.  It will not be visible outside of this package.".to_string(),
                2,
                5
            ),
            (
                "Duplicate class definition: Dup4. [at 3:14]".to_string(),
                3,
                14
            ),
        ],
        "{all:?}"
    );
}

#[test]
fn dup_function_over_class_errors_at_function_name() {
    let resolution = resolve_one(
        "package {\npublic class Dup7 { public function Dup7() {} }\nfunction Dup7():void {}\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![
            (
                "function 'Dup7' will be scoped to the default namespace: : internal.  It will not be visible outside of this package.".to_string(),
                3,
                10
            ),
            ("Duplicate function definition.".to_string(), 3, 10),
        ],
        "{all:?}"
    );
}

#[test]
fn dup_namespace_over_class_reports_at_class() {
    // A namespace definition repeating a class name reports the class
    // duplicate at the class's own name span (measured).
    let resolution = resolve_one(
        "package {\npublic class DupE3 { public function DupE3() {} }\nnamespace DupE3;\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![(
            "Duplicate class definition: DupE3. [at 2:14]".to_string(),
            2,
            14
        )],
        "{all:?}"
    );
}

#[test]
fn member_plain_fn_over_var_reports_override_then_dup() {
    let resolution = resolve_one(
        "package {\npublic class Dup14 { var mv:int; function mv():void {} public function Dup14() {} }\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![
            (
                "var 'mv' will be scoped to the default namespace: Dup14: internal.  It will not be visible outside of this package.".to_string(),
                2,
                26
            ),
            (
                "function 'mv' will be scoped to the default namespace: Dup14: internal.  It will not be visible outside of this package.".to_string(),
                2,
                43
            ),
            ("Incompatible override. [at 2:43]".to_string(), 2, 43),
            ("Duplicate function definition.".to_string(), 2, 43),
        ],
        "{all:?}"
    );
}

#[test]
fn static_and_instance_var_same_name_no_conflict() {
    // Static and instance members live in separate trait
    // sets (Java ASC class/instance builders): same-name
    // static+instance vars coexist without a conflict.
    let resolution = resolve_one(
        "package {\npublic class C1 { public static var v:int = 0; public var v:int = 1; public function C1() {} }\n}\n",
    );
    let all = messages(&resolution);
    assert!(
        !all.iter().any(|(m, _, _)| m.contains("conflict exists")),
        "{all:?}"
    );
}

#[test]
fn static_var_duplicate_still_conflicts() {
    let resolution = resolve_one(
        "package {\npublic class C2 { public static var v:int = 0; public static var v:int = 1; public function C2() {} }\n}\n",
    );
    let all = messages(&resolution);
    assert!(
        all.iter()
            .any(|(m, _, _)| m.contains("conflict exists with definition v")),
        "{all:?}"
    );
}

#[test]
fn static_and_instance_function_same_name_no_dup() {
    let resolution = resolve_one(
        "package {\npublic class C3 { public static function f():int { return 1; } public function f():int { return 2; } public function C3() {} }\n}\n",
    );
    let all = messages(&resolution);
    assert!(
        !all.iter()
            .any(|(m, _, _)| m.contains("Duplicate function definition")),
        "{all:?}"
    );
}

#[test]
fn member_fn_before_var_reports_only_conflict() {
    // Sequential order: the later var conflicts; the earlier function
    // does not retroactively duplicate against the not-yet-bound var.
    let resolution = resolve_one(
        "package {\npublic class DupF1 { function mv():void {} var mv:int; public function DupF1() {} }\n}\n",
    );
    let all = messages(&resolution);
    assert_eq!(
        all,
        vec![
            (
                "A conflict exists with definition mv in namespace internal. [at 2:48]".to_string(),
                2,
                48
            ),
            (
                "function 'mv' will be scoped to the default namespace: DupF1: internal.  It will not be visible outside of this package.".to_string(),
                2,
                31
            ),
            (
                "var 'mv' will be scoped to the default namespace: DupF1: internal.  It will not be visible outside of this package.".to_string(),
                2,
                48
            ),
        ],
        "{all:?}"
    );
}

#[test]
fn static_var_and_instance_accessor_share_a_name() {
    // Static slots live on the class object, accessors on the
    // instance: `static var locale` beside `get locale()` is no
    // duplicate (Flex `ResourceBundle` declares exactly this).
    let resolution = resolve_one(
        "package p {\npublic class A {\nstatic var locale:String;\npublic function get locale():String { return null; }\n}\n}\n",
    );
    assert!(
        resolution.errors().next().is_none(),
        "errors: {:?}",
        resolution.errors().collect::<Vec<_>>()
    );
    let instance = resolve_one(
        "package p {\npublic class A {\nvar locale:String;\npublic function get locale():String { return null; }\n}\n}\n",
    );
    assert!(
        messages(&instance)
            .iter()
            .any(|(m, _, _)| m == "Duplicate function definition."),
        "instance var still collides: {:?}",
        messages(&instance)
    );
}

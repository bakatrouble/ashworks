//! Semantics: inherited-definition conflicts (1152), member-initializer
//! double evaluation, binary/assignment/return coercions, and the
//! missing-namespace Lint warning — reference shapes from
//! `FlowAnalyzer.java:3324-3448`, `ConstantEvaluator.java:1560-1882`
//! + `:2627-2655` + `:3611`, `Context.java:765-789`.

use asc_frontend::parser::parse;
use asc_frontend::semantics::{Resolution, Resolver, Severity};
use asc_frontend::typed::{ClassView, MemberDetail, NamespaceView, NsKind, SharedTables};

fn resolve_files(files: &[(&str, &str)]) -> Resolution {
    let mut resolver = Resolver::new();
    for (path, src) in files {
        let program = parse(src).expect("fixture parses");
        resolver.add_source(path, &program);
    }
    resolver.finish()
}

fn resolve_catalog(src: &str, tables: &SharedTables) -> Resolution {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("Test.as", &program);
    resolver.finish_with_catalog(None, Some(tables))
}

fn errors(resolution: &Resolution) -> Vec<(String, u32, u32)> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            (
                d.message
                    .split(" [at ")
                    .next()
                    .unwrap_or(&d.message)
                    .to_string(),
                d.span.line,
                d.span.column,
            )
        })
        .collect()
}

fn warnings(resolution: &Resolution) -> Vec<String> {
    resolution
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .map(|d| d.message.clone())
        .collect()
}

const BASE_PUB: &str = "package {\npublic class Base { public var v; }\n}\n";
const TEST_PUB: &str =
    "package { import Base;\npublic class Test extends Base { public var v; }\n}\n";

#[test]
fn sibling_public_var_conflicts_inherited() {
    let resolution = resolve_files(&[("Base.as", BASE_PUB), ("Test.as", TEST_PUB)]);
    assert_eq!(
        errors(&resolution),
        vec![(
            "A conflict exists with inherited definition Base.v in namespace public.".to_string(),
            2,
            45
        )],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn sibling_internal_var_renders_public_in_default_package() {
    let base = "package {\npublic class Base { internal var v; }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", TEST_PUB)]);
    assert_eq!(
        errors(&resolution),
        vec![(
            "A conflict exists with inherited definition Base.v in namespace public.".to_string(),
            2,
            45
        )],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn sibling_protected_var_renders_protected() {
    let base = "package {\npublic class Base { protected var v; }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", TEST_PUB)]);
    assert_eq!(
        errors(&resolution),
        vec![(
            "A conflict exists with inherited definition Base.v in namespace protected."
                .to_string(),
            2,
            45
        )],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn sibling_private_var_never_conflicts() {
    let base = "package {\npublic class Base { private var v; }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", TEST_PUB)]);
    assert!(
        errors(&resolution).is_empty(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn sibling_static_var_never_conflicts() {
    let base = "package {\npublic class Base { public static var v; }\n}\n";
    let test =
        "package { import Base;\npublic class Test extends Base { public static var v; }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", test)]);
    assert!(
        errors(&resolution).is_empty(),
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn sibling_const_and_method_bases_conflict() {
    for base_body in [
        "public const v:int = 1;",
        "public function get v():int { return 1; }",
        "public function set v(x:int):void {}",
        "public function v():void {}",
    ] {
        let base = format!("package {{\npublic class Base {{ {base_body} }}\n}}\n");
        let resolution = resolve_files(&[("Base.as", &base), ("Test.as", TEST_PUB)]);
        assert_eq!(
            errors(&resolution).len(),
            1,
            "{base_body}: {:?}",
            resolution.diagnostics
        );
        assert!(
            errors(&resolution)[0].0.starts_with(
                "A conflict exists with inherited definition Base.v in namespace public."
            ),
            "{base_body}: {:?}",
            resolution.diagnostics
        );
    }
}

#[test]
fn three_level_fullname_names_declaring_ancestor() {
    let g = "package {\npublic class G { public var v; }\n}\n";
    let m = "package { import G;\npublic class M extends G {}\n}\n";
    let t = "package { import M;\npublic class Test extends M { public var v; }\n}\n";
    let resolution = resolve_files(&[("G.as", g), ("M.as", m), ("Test.as", t)]);
    assert_eq!(
        errors(&resolution),
        vec![(
            "A conflict exists with inherited definition G.v in namespace public.".to_string(),
            2,
            42
        )],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn repeated_conflicting_var_errors_twice_without_internal_conflict() {
    // The first conflicting definition allocates no own slot, so the
    // repeat conflicts inherited again (`FlowAnalyzer.java:3433`).
    let resolution = resolve_files(&[
        ("Base.as", BASE_PUB),
        (
            "Test.as",
            "package { import Base;\npublic class Test extends Base { public var v; public var v; }\n}\n",
        ),
    ]);
    let errs = errors(&resolution);
    assert_eq!(errs.len(), 2, "{:?}", resolution.diagnostics);
    assert!(
        errs.iter().all(
            |(msg, _, _)| msg.starts_with("A conflict exists with inherited definition Base.v")
        ),
        "{errs:?}"
    );
}

#[test]
fn final_base_errors_and_suppresses_inherited_conflict() {
    let base = "package {\npublic final class Base { public var v; }\n}\n";
    let resolution = resolve_files(&[("Base.as", base), ("Test.as", TEST_PUB)]);
    assert_eq!(
        errors(&resolution),
        vec![("Base class is final.".to_string(), 2, 27)],
        "{:?}",
        resolution.diagnostics
    );
}

fn detail(
    name: &str,
    ns: NamespaceView,
    has_get: bool,
    has_set: bool,
    has_method: bool,
) -> MemberDetail {
    MemberDetail {
        name: name.to_string(),
        namespaces: vec![ns],
        has_get,
        has_set,
        has_method,
        is_static: false,
        is_const: false,
        is_final: false,
        is_data: false,
        param_types: Vec::new(),
        value_type: None,
        init_null: false,
    }
}

/// External (ABC-shaped) chain: Application -> UIComponent, whose
/// public `x` accessor is aliased under the IFlexDisplayObject and
/// IVisualElement interface namespaces (the framework message).
fn framework_tables() -> SharedTables {
    let mut tables = SharedTables::new();
    let iface = |name: &str| ClassView {
        qname: name.to_string(),
        base: None,
        interfaces: vec![],
        members: vec!["x".to_string()],
        member_details: vec![detail(
            "x",
            NamespaceView {
                kind: NsKind::Custom,
                uri: name.rsplit_once('.').map_or_else(
                    || name.to_string(),
                    |(pkg, simple)| format!("{pkg}:{simple}"),
                ),
            },
            true,
            true,
            false,
        )],
        is_interface: true,
        is_final: false,
        is_dynamic: false,
        partial_traits: false,
    };
    tables.insert(iface("mx.core.IFlexDisplayObject"));
    tables.insert(iface("mx.core.IVisualElement"));
    tables.insert(ClassView {
        qname: "flash.display.DisplayObject".to_string(),
        base: Some("Object".to_string()),
        interfaces: vec![],
        members: vec!["x".to_string()],
        member_details: vec![detail("x", NamespaceView::public(), true, true, false)],
        is_interface: false,
        is_final: false,
        is_dynamic: false,
        partial_traits: false,
    });
    tables.insert(ClassView {
        qname: "mx.core.UIComponent".to_string(),
        base: Some("flash.display.DisplayObject".to_string()),
        interfaces: vec![
            "mx.core.IFlexDisplayObject".to_string(),
            "mx.core.IVisualElement".to_string(),
        ],
        members: vec!["x".to_string()],
        member_details: vec![detail("x", NamespaceView::public(), true, true, false)],
        is_interface: false,
        is_final: false,
        is_dynamic: false,
        partial_traits: false,
    });
    tables.insert(ClassView {
        qname: "spark.components.Application".to_string(),
        base: Some("mx.core.UIComponent".to_string()),
        interfaces: vec![],
        members: vec![],
        member_details: vec![],
        is_interface: false,
        is_final: false,
        is_dynamic: false,
        partial_traits: false,
    });
    tables
}

#[test]
fn external_ui_component_message_matches_framework() {
    let tables = framework_tables();
    let resolution = resolve_catalog(
        "package { import spark.components.Application;\npublic class Main extends Application { var x; }\n}\n",
        &tables,
    );
    assert_eq!(
        errors(&resolution),
        vec![(
            "A conflict exists with inherited definition mx.core:UIComponent.x in namespace public mx.core:IFlexDisplayObject mx.core:IVisualElement public.".to_string(),
            2,
            45
        )],
        "{:?}",
        resolution.diagnostics
    );
}

#[test]
fn object_methods_do_not_conflict_but_vars_do() {
    // Intrinsic `Object` methods define no GET name: `var toString`
    // is clean even with the method on the external chain head.
    let mut tables = SharedTables::new();
    tables.insert(ClassView {
        qname: "Object".to_string(),
        base: None,
        interfaces: vec![],
        members: vec!["toString".to_string(), "message".to_string()],
        member_details: vec![
            detail("toString", NamespaceView::public(), false, false, true),
            detail("message", NamespaceView::public(), true, true, false),
        ],
        is_interface: false,
        is_final: false,
        is_dynamic: false,
        partial_traits: false,
    });
    let clean = resolve_catalog(
        "package {\npublic class Test extends Object { public var toString; }\n}\n",
        &tables,
    );
    assert!(errors(&clean).is_empty(), "{:?}", clean.diagnostics);
    let hit = resolve_catalog(
        "package {\npublic class Test extends Object { public var message; }\n}\n",
        &tables,
    );
    assert_eq!(
        errors(&hit),
        vec![(
            "A conflict exists with inherited definition Object.message in namespace public."
                .to_string(),
            2,
            47
        )],
        "{:?}",
        hit.diagnostics
    );
}

#[test]
fn unqualified_member_warns_missing_namespace() {
    let resolution = resolve_files(&[(
        "Test.as",
        "package {\npublic class Test {\nvar x:int;\nfunction f():void {}\n}\n}\n",
    )]);
    let warns = warnings(&resolution);
    assert!(
        warns.iter().any(|w| w
            == "var 'x' will be scoped to the default namespace: Test: internal.  It will not be visible outside of this package."),
        "{warns:?}"
    );
    assert!(
        warns.iter().any(|w| w
            == "function 'f' will be scoped to the default namespace: Test: internal.  It will not be visible outside of this package."),
        "{warns:?}"
    );
}

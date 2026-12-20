//! Semantics: override-matrix extensions (gram2) —
//! framework-catalog unmarked overrides, the super-undefined-method
//! pin, and the validate-path mirrors of the FlowAnalyzer matrix
//! (`validate/checks.rs`: final messages, const SET slots, return
//! signatures, accessor pairing).

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::validate::check_sources;
use ash_asc_semantics::semantics::{Resolution, Resolver, Severity};
use ash_asc_semantics::typed::{ClassView, MemberDetail, NamespaceView, SharedTables};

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

const INC: &str = "Incompatible override.";
const NOT_MARKED: &str = "Overriding a function that is not marked for override.";
const FINAL_ACCESSOR: &str = "Cannot override a final accessor.";
const ACCESSOR_TYPES: &str = "Accessor types must match.";

fn owned(v: &[&str]) -> Vec<String> {
    v.iter().map(ToString::to_string).collect()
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
        attr_words: Vec::new(),
        is_class: false,
    }
}

fn framework_tables() -> SharedTables {
    let mut tables = SharedTables::new();
    tables.insert(ClassView {
        qname: "mx.core.UIComponent".to_string(),
        base: None,
        interfaces: vec![],
        members: vec!["createChildren".to_string(), "width".to_string()],
        member_details: vec![
            detail(
                "createChildren",
                NamespaceView::protected("mx.core:UIComponent"),
                false,
                false,
                true,
            ),
            detail("width", NamespaceView::public(), true, false, false),
        ],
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
fn framework_unmarked_overrides_match_reference_shapes() {
    let src = "package {\npublic class Test extends spark.components.Application { public function createChildren():void {} }\n}\n";
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("Test.as", &program);
    let resolution = resolver.finish_with_catalog(None, Some(&framework_tables()));
    assert_eq!(error_messages(&resolution), owned(&[INC, NOT_MARKED]));

    let src = "package {\npublic class Test extends spark.components.Application { public function get width():Number { return 0; } }\n}\n";
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("Test.as", &program);
    let resolution = resolver.finish_with_catalog(None, Some(&framework_tables()));
    assert_eq!(error_messages(&resolution), owned(&[NOT_MARKED]));
}

#[test]
fn super_undefined_method_through_static_type() {
    //  item 2 pin: `super.f(...)` with no `f` on the static
    // superclass type is the strict undefined-method error (1061).
    let mut tables = SharedTables::new();
    tables.insert(ClassView {
        qname: "B".to_string(),
        base: None,
        interfaces: vec![],
        members: vec!["h".to_string()],
        member_details: vec![detail("h", NamespaceView::public(), false, false, true)],
        is_interface: false,
        is_final: false,
        is_dynamic: false,
        partial_traits: false,
    });
    let src = "package {\npublic class Test extends B { public function g():void { super.f(true); } }\n}\n";
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("Test.as", &program);
    let resolution = resolver.finish_with_catalog(None, Some(&tables));
    let messages = error_messages(&resolution);
    assert!(
        messages.iter().any(|m| m
            == "Call to a possibly undefined method f through a reference with static type B."),
        "{messages:?}"
    );
}

fn validate_bodies(files: &[(&str, &str)]) -> Vec<String> {
    check_sources(files, true)
        .iter()
        .map(|d| d.body.clone())
        .collect()
}

#[test]
fn validate_final_accessor_and_const_setter() {
    let bodies = validate_bodies(&[
        (
            "B.as",
            "package { public class B { public final function get x():int { return 0; } } }",
        ),
        (
            "Main.as",
            "package { public class Main extends B { override public function get x():int { return 0; } } }",
        ),
    ]);
    assert_eq!(bodies, owned(&[FINAL_ACCESSOR]));

    // A const slot defines a SET name (`Builder.java:319-320`): the
    // marked setter is incompatible, not override-not-found.
    let bodies = validate_bodies(&[
        (
            "B.as",
            "package { public class B { public const x:int = 1; } }",
        ),
        (
            "Main.as",
            "package { public class Main extends B { override public function set x(v:int):void {} } }",
        ),
    ]);
    assert_eq!(bodies, owned(&[INC]));
}

#[test]
fn validate_return_type_and_pairing() {
    let bodies = validate_bodies(&[
        (
            "B.as",
            "package { public class B { public function x():int { return 0; } } }",
        ),
        (
            "Main.as",
            "package { public class Main extends B { override public function x():String { return \"\"; } } }",
        ),
    ]);
    assert_eq!(bodies, owned(&[INC]));

    // Signature mismatch first, then accessor-pair agreement
    // against the inherited setter (`ConstantEvaluator.java:2789`
    // before `:2716` in evaluation order).
    let bodies = validate_bodies(&[
        (
            "B.as",
            "package { public class B { public function get x():int { return 0; } public function set x(v:int):void {} } }",
        ),
        (
            "Main.as",
            "package { public class Main extends B { override public function get x():String { return \"\"; } } }",
        ),
    ]);
    assert_eq!(bodies, owned(&[INC, ACCESSOR_TYPES]));
}

#[test]
fn validate_kind_mismatch_also_checks_final() {
    let bodies = validate_bodies(&[
        (
            "B.as",
            "package { public class B { public final function x():void {} } }",
        ),
        (
            "Main.as",
            "package { public class Main extends B { override public function get x():int { return 0; } } }",
        ),
    ]);
    assert_eq!(bodies, owned(&[INC, FINAL_ACCESSOR]));
}

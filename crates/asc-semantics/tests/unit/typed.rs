//! Lowering tests (was `typed.rs` unit tests).

use asc_parser::parser::parse;
use asc_semantics::semantics::{DefinitionCatalog, Resolver};
use asc_semantics::typed::{
    CallKind, ClassCatalog, ImportContext, ImportFactKind, Lowering, SharedTables,
};

fn lowering_of(src: &str) -> Lowering {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.lowering(None, None)
}

#[test]
fn lowering_reports_bare_method_and_new_calls() {
    let lowering = lowering_of(
        r"
            package {
                public class T {
                    public function run():void {
                        helper(1);
                        this.present();
                        var w:Widget = new Widget();
                        w.paint();
                        unknownDeep();
                    }
                    public function present():void {}
                }
            }
        ",
    );
    let kinds: Vec<(String, CallKind, Option<String>)> = lowering
        .calls
        .iter()
        .map(|c| (c.name.clone(), c.kind, c.receiver_static.clone()))
        .collect();
    assert!(
        kinds.contains(&("helper".to_string(), CallKind::Bare, None)),
        "{kinds:?}"
    );
    assert!(
        kinds.contains(&(
            "present".to_string(),
            CallKind::Method,
            Some("T".to_string())
        )),
        "{kinds:?}"
    );
    // `new Widget()` reports the callee as a New call …
    assert!(
        kinds.contains(&("Widget".to_string(), CallKind::New, None)),
        "{kinds:?}"
    );
    // … and flow-typing gives `w` the `Widget` receiver type.
    assert!(
        kinds.contains(&(
            "paint".to_string(),
            CallKind::Method,
            Some("Widget".to_string())
        )),
        "{kinds:?}"
    );
    assert!(
        kinds.contains(&("unknownDeep".to_string(), CallKind::Bare, None)),
        "{kinds:?}"
    );
}

#[test]
fn lowering_vars_carry_declared_and_flow_types() {
    let lowering = lowering_of(
        r"
            function f(a:String, b):void {
                var typed:Widget;
                var inferred = new Widget();
                var plain;
            }
        ",
    );
    let var = |name: &str| {
        lowering
            .vars
            .iter()
            .find(|v| v.name == name)
            .unwrap_or_else(|| panic!("var {name}"))
    };
    assert_eq!(var("a").declared, "String");
    assert_eq!(var("a").flow, "String");
    assert_eq!(var("b").declared, "*");
    assert_eq!(var("b").flow, "*");
    assert_eq!(var("typed").declared, "Widget");
    // `new Widget()` narrows the absent declaration.
    assert_eq!(var("inferred").flow, "Widget");
    assert_eq!(var("plain").flow, "*");
}

#[test]
fn lowering_imports_classify_package_sites() {
    let lowering = lowering_of(
        r"
            package p.q {
                import a.b.Widget;
                import a.util.*;
                import Top;
                public class T {}
            }
            package {
                import flash.events.Event;
                public class U {}
            }
        ",
    );
    let got: Vec<(String, ImportFactKind, Option<String>, ImportContext)> = lowering
        .imports
        .iter()
        .map(|f| (f.path.clone(), f.kind, f.local.clone(), f.context.clone()))
        .collect();
    assert_eq!(
        got,
        [
            (
                "a.b.Widget".to_string(),
                ImportFactKind::Explicit,
                Some("Widget".to_string()),
                ImportContext::Package("p.q".to_string()),
            ),
            (
                "a.util".to_string(),
                ImportFactKind::Wildcard,
                None,
                ImportContext::Package("p.q".to_string()),
            ),
            (
                "Top".to_string(),
                ImportFactKind::Bare,
                None,
                ImportContext::Package("p.q".to_string()),
            ),
            (
                "flash.events.Event".to_string(),
                ImportFactKind::Explicit,
                Some("Event".to_string()),
                ImportContext::Package(String::new()),
            ),
        ]
    );
}

#[test]
fn lowering_imports_classify_outside_package_and_class_body() {
    let lowering = lowering_of(
        r"
            import outside.Thing;
            package p {
                import inpkg.Kept;
                public class T {
                    import inner.body.Used;
                    import inner.wild.*;
                    public function m():void {}
                }
            }
        ",
    );
    let got: Vec<(String, ImportFactKind, ImportContext)> = lowering
        .imports
        .iter()
        .map(|f| (f.path.clone(), f.kind, f.context.clone()))
        .collect();
    // Collection walks packages before outside-package statements.
    assert_eq!(
        got,
        [
            (
                "inpkg.Kept".to_string(),
                ImportFactKind::Explicit,
                ImportContext::Package("p".to_string()),
            ),
            (
                "inner.body.Used".to_string(),
                ImportFactKind::Explicit,
                ImportContext::ClassBody("p.T".to_string()),
            ),
            (
                "inner.wild".to_string(),
                ImportFactKind::Wildcard,
                ImportContext::ClassBody("p.T".to_string()),
            ),
            (
                "outside.Thing".to_string(),
                ImportFactKind::Explicit,
                ImportContext::OutsidePackage,
            ),
        ],
        "{got:?}"
    );
}

#[test]
fn shared_tables_merge_and_resolve() {
    let mut r1 = Resolver::new();
    r1.add_source(
        "A.as",
        &parse("package p { public class A { public function m():void {} } }").unwrap(),
    );
    let res1 = r1.finish();
    let mut shared = SharedTables::new();
    shared.insert_resolution(&res1);
    assert!(shared.contains("p.A"));
    assert!(!shared.contains("p.B"));
    let view = shared.class_view("p.A").expect("view");
    assert!(view.members.contains(&"m".to_string()));
    // `DefinitionCatalog` boundary works through the same table.
    assert!(shared.has_definition("p.A"));
    assert!(shared.has_definition("p:A"));
    // Package-hint resolution + deterministic any-package fallback.
    assert_eq!(shared.resolve_class(Some("p"), "A").unwrap().qname, "p.A");
    assert_eq!(shared.resolve_class(None, "A").unwrap().qname, "p.A");
    let fallback = &shared.resolve_class(Some("q"), "A").unwrap().qname;
    assert!(
        fallback.split(['.', ':']).next_back() == Some("A"),
        "{fallback}"
    );
}

//! Lowering tests (was `typed.rs` unit tests).

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{DefinitionCatalog, Resolver};
use ash_asc_semantics::typed::{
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
fn lowering_classes_index_top_level_definitions() {
    let lowering = lowering_of(
        r"
        package a {
            dynamic public class Widget {
                public var n:int;
                public function fa():void {}
                public function get g():int { return n; }
            }
            public interface I {
                function m():void;
            }
        }
        package b {
            public class T extends a.Widget {
                public class Inner {}
            }
        }
        class Outside {
            function fo():void {}
        }
        ",
    );
    let got: Vec<(String, String, bool, bool, Vec<String>)> = lowering
        .classes
        .iter()
        .map(|c| {
            (
                c.dotted.clone(),
                c.package.clone(),
                c.is_interface,
                c.is_dynamic,
                c.members.iter().map(|m| m.name.clone()).collect(),
            )
        })
        .collect();
    // Outside-`package` definitions index first; the nested
    // `Inner` is a member fact of `b.T`, not a top-level fact.
    assert_eq!(
        got,
        [
            (
                "Outside".to_string(),
                String::new(),
                false,
                false,
                vec!["fo".to_string()],
            ),
            (
                "a.Widget".to_string(),
                "a".to_string(),
                false,
                true,
                vec!["n".to_string(), "fa".to_string(), "g".to_string()],
            ),
            (
                "a.I".to_string(),
                "a".to_string(),
                true,
                false,
                vec!["m".to_string()],
            ),
            (
                "b.T".to_string(),
                "b".to_string(),
                false,
                false,
                vec!["Inner".to_string()],
            ),
        ],
        "{got:?}"
    );
    assert!(lowering.classes[0].outside_package);
    assert!(lowering.classes[1..].iter().all(|c| !c.outside_package));
    let widget = &lowering.classes[1];
    assert_eq!(widget.base, None);
    let t = &lowering.classes[3];
    assert_eq!(t.base.as_deref(), Some("a.Widget"));
    assert_eq!(
        t.members[0].kind,
        ash_asc_semantics::typed::MemberFactKind::Class
    );
    let n = &lowering.classes[1].members[0];
    assert_eq!(n.kind, ash_asc_semantics::typed::MemberFactKind::Slot);
    assert_eq!(n.ty.as_deref(), Some("int"));
    assert_eq!(n.attr_words, ["public"]);
    let g = &lowering.classes[1].members[2];
    assert_eq!(g.kind, ash_asc_semantics::typed::MemberFactKind::Getter);
    assert_eq!(g.ret.as_deref(), Some("int"));
}

#[test]
fn lowering_classes_single_package_absorbs_outside_definitions() {
    // A single-package file absorbs outside-`package` definitions
    // into that package's script at emission, so their facts carry
    // the unit package (same-file references resolve to the emitted
    // trait's namespace); `outside_package` stays set so the
    // cross-unit census still excludes them.
    let lowering = lowering_of(
        r"
        package p {
            public class T {}
        }
        class Helper {}
        ",
    );
    let helper = lowering
        .classes
        .iter()
        .find(|c| c.short == "Helper")
        .expect("helper fact");
    assert!(helper.outside_package);
    assert_eq!(helper.package, "p");
    assert_eq!(helper.dotted, "p.Helper");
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

#[test]
fn lowering_referenced_census_replicates_walk_quirks() {
    let lowering = lowering_of(
        "package p {\n\
             public class T {\n\
                 public var w:acme.Widget;\n\
                 public function m(c:Vector.<acme.Gadget>):void {\n\
                     trace(Widget);\n\
                     var f = function():void { var x:Hidden; };\n\
                     try { risky(); } catch (e:acme.Err) { report(e); }\n\
                 }\n\
             }\n\
         }",
    );
    let names: Vec<String> = lowering
        .referenced
        .iter()
        .map(|q| q.dotted().to_string())
        .collect();
    // Sorted by (package, name) + deduped.
    let keys: Vec<(String, String)> = lowering
        .referenced
        .iter()
        .map(|q| (q.package.as_str().to_string(), q.name.as_str().to_string()))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(keys, sorted, "{keys:?}");
    let has = |n: &str| names.iter().any(|x| x == n);
    // Type heads in full and short form.
    assert!(has("acme.Widget") && has("Widget"), "{names:?}");
    assert!(
        has("Vector") && has("acme.Gadget") && has("Gadget"),
        "{names:?}"
    );
    assert!(has("acme.Err") && has("Err"), "{names:?}");
    assert!(has("risky") && has("report"), "{names:?}");
    // The reference parser drops bare trace(...) statements, and the
    // census does not descend into anonymous function bodies: neither
    // name appears from those positions (Widget still appears via the
    // field type above).
    assert!(!has("Hidden"), "{names:?}");
}

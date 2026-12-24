//! Dependency-query tests (was `semantics.rs` unit tests, part 3).

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{DefinitionCatalog, DepKind, Dependency, Resolver};
use std::collections::HashSet;

fn referenced(src: &str, catalog: Option<&dyn DefinitionCatalog>) -> Vec<Dependency> {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.referenced_definitions(catalog)
}

fn qnames(deps: &[Dependency]) -> Vec<&str> {
    deps.iter().map(|d| d.qname.as_str()).collect()
}

#[test]
fn dep_kinds_cover_ins_e() {
    // `extends` → i, `use namespace` qualifier → n, type → s.
    let deps = referenced(
        r"
            package foo {
                import flash.display.Sprite;
                import mx.controls.Button;
                import mx.core.mx_internal;
                public class Widget extends Sprite {
                    public var label:Button;
                    public function f():void {
                        use namespace mx_internal;
                    }
                }
            }
        ",
        None,
    );
    let names = qnames(&deps);
    assert_eq!(
        names,
        vec![
            "flash.display.Sprite",
            "mx.controls.Button",
            "mx.core.mx_internal"
        ],
        "{names:?}"
    );
    let kind_of = |qname: &str| {
        deps.iter()
            .find(|d| d.qname == qname)
            .map(|d| d.kind.code())
    };
    assert_eq!(kind_of("flash.display.Sprite"), Some("i"));
    assert_eq!(kind_of("mx.controls.Button"), Some("s"));
    assert_eq!(kind_of("mx.core.mx_internal"), Some("n"));
    // Builtins (`String`, `trace`, …) are scope bindings, never deps.
    let builtins = referenced("var label:String; trace(label);", None);
    assert!(builtins.is_empty(), "{builtins:?}");
}

#[test]
fn builtins_and_locals_are_never_deps() {
    let deps = referenced(
        r#"
            var x:int = 1;
            function f(a:String):void {
                trace(typeof a);
            }
            f("hi");
        "#,
        None,
    );
    assert!(deps.is_empty(), "{deps:?}");
}

#[test]
fn wildcard_import_resolves_per_use_no_spec_emitted() {
    // `import mx.controls.*` + use of `Button` yields exactly
    // `mx.controls.Button` — never the `mx.controls.*` spec.
    let deps = referenced(
        r"
            package {
                import mx.controls.*;
                public class T {
                    public var b:Button;
                    public function f():void { trace(b); }
                }
            }
        ",
        None,
    );
    let names = qnames(&deps);
    assert_eq!(names, vec!["mx.controls.Button"], "{names:?}");
    assert!(
        names.iter().all(|n| !n.ends_with(".*")),
        "wildcard spec leaked: {names:?}"
    );
}

/// A supplied catalog that verifies no wildcard candidate must not mint an
/// unverified dep in the first wildcard package (`flash.display.Event`);
/// catalog-less harvests keep the fallback.
#[test]
fn wildcard_with_catalog_mints_no_unverified_external_dep() {
    let src = r"
            package {
                import flash.display.*;
                import flash.events.*;
                import flash.geom.*;
                public class T {
                    public function f(e:Event, p:Point):void {}
                }
            }
    ";
    let empty: HashSet<String> = HashSet::new();
    let deps = referenced(src, Some(&empty));
    assert!(qnames(&deps).is_empty(), "no unverified deps: {deps:?}");
    let mut catalog = HashSet::new();
    catalog.insert("flash.events.Event".to_string());
    catalog.insert("flash.geom.Point".to_string());
    let deps = referenced(src, Some(&catalog));
    assert_eq!(
        qnames(&deps),
        vec!["flash.events.Event", "flash.geom.Point"],
        "{deps:?}"
    );
    let deps = referenced(src, None);
    assert!(
        qnames(&deps).contains(&"flash.display.Event"),
        "catalog-less harvest keeps the external fallback: {deps:?}"
    );
}

#[test]
fn unused_imports_emit_no_deps() {
    let deps = referenced(
        r"
            package {
                import mx.controls.Button;
                import mx.controls.Label;
                public class T {
                    public var b:Button;
                }
            }
        ",
        None,
    );
    assert_eq!(qnames(&deps), vec!["mx.controls.Button"], "{deps:?}");
}

#[test]
fn same_file_siblings_emit_no_self_deps() {
    let deps = referenced(
        r"
            package foo {
                public class A extends B {}
                public class B {
                    public function f():B { return this; }
                }
            }
        ",
        None,
    );
    assert!(deps.is_empty(), "{deps:?}");
}

#[test]
fn catalog_resolves_non_external_wildcards() {
    // Custom-SWC package (`comps.*`, no external prefix) resolves only
    // via the catalog trait boundary.
    let src = r"
            package {
                import comps.*;
                public class T {
                    public var w:Widget;
                }
            }
    ";
    assert!(referenced(src, None).is_empty());
    let mut catalog = HashSet::new();
    catalog.insert("comps.Widget".to_string());
    let deps = referenced(src, Some(&catalog));
    assert_eq!(qnames(&deps), vec!["comps.Widget"], "{deps:?}");
    assert_eq!(deps[0].kind, DepKind::Signature);
}

#[test]
fn method_calls_emit_receiver_not_method() {
    // `Utils.check(..)` never depends on the bare method name `check`.
    // A bare-identifier receiver is not a dependency edge either: the
    // reference records no edge for static-call receivers (neither same
    // package nor imported — verified by direct reference runs, which
    // leave the sibling unlinked), so only the method-name absence is
    // asserted here.
    let assert_src = r"
            package com.adobe.test {
                import com.adobe.test.Utils;
                public class Assert {
                    public static function expectEq(a:String, b:String):Boolean {
                        return Utils.check(a, b);
                    }
                }
            }
    ";
    let utils_src = r"
            package com.adobe.test {
                public class Utils {
                    public static function check(a:String, b:String):Boolean {
                        return a == b;
                    }
                }
            }
    ";
    let mut resolver = Resolver::new();
    resolver.add_source("Assert.as", &parse(assert_src).unwrap());
    resolver.add_source("Utils.as", &parse(utils_src).unwrap());
    let deps = resolver.referenced_definitions(None);
    let names = qnames(&deps);
    assert!(!names.contains(&"check"), "{names:?}");
    assert!(!names.contains(&"com.adobe.test.Utils"), "{names:?}");
}

struct StubCatalog {
    defs: HashSet<String>,
}

impl DefinitionCatalog for StubCatalog {
    fn has_definition(&self, qname: &str) -> bool {
        self.defs.contains(qname)
    }
}

#[test]
fn top_level_sibling_bare_names_are_dependencies() {
    // `As3vinterfaces00.as` shape: top-level `P`/`Q` used from `Main`
    // resolve against the catalog (staged siblings) — builtins never
    // reach the check (they bind in the global scope).
    let catalog = StubCatalog {
        defs: ["P".to_string(), "Q".to_string()].into_iter().collect(),
    };
    let deps = referenced(
        "package { public class Main { public function f():void { var p:P = new Q(); trace(p); } } }",
        Some(&catalog),
    );
    let names = qnames(&deps);
    assert!(names.contains(&"P"), "{names:?}");
    assert!(names.contains(&"Q"), "{names:?}");
}

#[test]
fn namespace_qualified_definitions_depend_on_the_namespace() {
    // `nsP function get()` records an `n`-kind edge on the sibling
    // namespace (the `as3-w-namespacesx-00` shape).
    let catalog = StubCatalog {
        defs: ["nsP".to_string()].into_iter().collect(),
    };
    let deps = referenced(
        "package { public class H1 { nsP function get():int { return 1; } } }",
        Some(&catalog),
    );
    assert!(
        deps.iter()
            .any(|d| d.qname == "nsP" && d.kind == DepKind::Namespace),
        "{deps:?}"
    );
}

/// Java `SyntaxTreeEvaluator.processEventMetaData`
/// (`SyntaxTreeEvaluator.java:488-495`): a class-level
/// `[Event(type="…")]` adds `NameFormatter.toMultiName(type)` to
/// `unit.expressions` — a dotted/colon type is a QName dependency,
/// a bare type is a MultiName `CULinkable` drops. Member-level
/// `[Event]` never records (the `isClassDefinition` branch only).
#[test]
fn class_event_metadata_type_is_expression_dep_only_when_qualified() {
    let mut catalog = HashSet::new();
    catalog.insert("flash.events.Event".to_string());
    let deps = referenced(
        r#"package { [Event(name="ready", type="flash.events.Event")] public class T {} }"#,
        Some(&catalog),
    );
    assert!(
        deps.iter()
            .any(|d| d.qname == "flash.events.Event" && d.kind == DepKind::Expression),
        "{deps:?}"
    );
    let bare = referenced(
        r#"package { import flash.events.Event; [Event(name="ready", type="Event")] public class T {} }"#,
        Some(&catalog),
    );
    assert!(!bare.iter().any(|d| d.qname.contains("Event")), "{bare:?}");
    let member = referenced(
        r#"package { public class T { [Event(name="ready", type="flash.events.Event")] public var x:int; } }"#,
        Some(&catalog),
    );
    assert!(
        !member.iter().any(|d| d.qname.contains("Event")),
        "{member:?}"
    );
}

/// Explicit `XML`/`XMLList` references (type annotations, `new`)
/// are recorded unresolved references in Java (`unit.types` /
/// `unit.expressions` via `As3Compiler.java:606-609`), while XML
/// literals are constants that record nothing. Measured against the
/// reference linker report (literal-only units carry no `XML` dep).
#[test]
fn explicit_xml_refs_are_deps_xml_literals_are_not() {
    let literal = referenced(
        "package { public class T { public function f():void { var x:* = <a>hit</a>; } } }",
        None,
    );
    assert!(
        !literal.iter().any(|d| d.qname == "XML"),
        "literal: {literal:?}"
    );
    let typed = referenced(
        "package { public class T { public function f(x:XML):XMLList { return null; } } }",
        None,
    );
    assert!(
        typed
            .iter()
            .any(|d| d.qname == "XML" && d.kind == DepKind::Signature),
        "typed: {typed:?}"
    );
    assert!(
        typed
            .iter()
            .any(|d| d.qname == "XMLList" && d.kind == DepKind::Signature),
        "typed: {typed:?}"
    );
    let constructed = referenced(
        "package { public class T { public function f():void { var x:XML = new XML('<a/>'); } } }",
        None,
    );
    assert!(
        constructed.iter().any(|d| d.qname == "XML"),
        "constructed: {constructed:?}"
    );
}

#[test]
fn wildcard_static_call_receiver_is_a_dependency_when_verified() {
    // `Alert.show(…)` under `import mx.controls.*;` records an
    // expression edge on the wildcard-resolved class
    // (`FlowAnalyzer.processImports`, `FlowAnalyzer.java:2547-2582`):
    // the reference links the Alert subtree for exactly this shape.
    // Without a catalog verdict the candidate stays unverified and
    // no edge is minted.
    let src = r"
            package {
                import mx.controls.*;
                public class T {
                    public function f():void { Alert.show('x'); }
                }
            }
    ";
    let mut catalog = HashSet::new();
    catalog.insert("mx.controls.Alert".to_string());
    let deps = referenced(src, Some(&catalog));
    assert!(
        deps.iter()
            .any(|d| d.qname == "mx.controls.Alert" && d.kind == DepKind::Expression),
        "{deps:?}"
    );
    let unverified = referenced(src, None);
    assert!(
        !qnames(&unverified).contains(&"mx.controls.Alert"),
        "{unverified:?}"
    );
    // In-class imports (the generated MXML script block) resolve the
    // same way through the class scope.
    let in_class = r"
            package {
                public class T {
                    import mx.controls.*;
                    public function f():void { Alert.show('x'); }
                }
            }
    ";
    let deps = referenced(in_class, Some(&catalog));
    assert!(
        deps.iter()
            .any(|d| d.qname == "mx.controls.Alert" && d.kind == DepKind::Expression),
        "{deps:?}"
    );
}

#[test]
fn dep_kind_codes_match_swc_catalog_types() {
    assert_eq!(DepKind::Inheritance.code(), "i");
    assert_eq!(DepKind::Namespace.code(), "n");
    assert_eq!(DepKind::Signature.code(), "s");
    assert_eq!(DepKind::Expression.code(), "e");
    assert_eq!(DepKind::from_code("i"), Some(DepKind::Inheritance));
    assert_eq!(DepKind::from_code("n"), Some(DepKind::Namespace));
    assert_eq!(DepKind::from_code("s"), Some(DepKind::Signature));
    assert_eq!(DepKind::from_code("e"), Some(DepKind::Expression));
    assert_eq!(DepKind::from_code("x"), None);
}

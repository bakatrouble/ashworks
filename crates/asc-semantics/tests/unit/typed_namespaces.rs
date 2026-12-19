//! Namespace facts (FLEX-341 S0): top-level `NamespaceFact` rows
//! and per-class `ns_defs` defaults, mirroring the emitter's
//! `index.rs` side tables.

use asc_parser::parser::parse;
use asc_semantics::semantics::Resolver;
use asc_semantics::typed::{Lowering, NsDefKind};

fn lowering_of(src: &str) -> Lowering {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.lowering(None, None)
}

#[test]
fn namespace_facts_carry_literals_in_index_order() {
    let lowering = lowering_of(
        "namespace Outside = \"urn:outside\";\n\
         namespace Plain;\n\
         function f():void { namespace Local = \"urn:local\"; }\n\
         package p.q {\n\
             namespace Inside = \"urn:inside\";\n\
             namespace Computed = make();\n\
             public class T {}\n\
         }\n\
         package {\n\
             namespace Inside = \"urn:second\";\n\
         }",
    );
    let got: Vec<(&str, Option<&str>, &str)> = lowering
        .namespaces
        .iter()
        .map(|f| {
            (
                f.name.as_str(),
                f.uri_literal.as_deref(),
                f.pkg_uri.as_str(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("Outside", Some("urn:outside"), ""),
            ("Plain", None, ""),
            ("Inside", Some("urn:inside"), "p.q"),
            ("Computed", None, "p.q"),
            ("Inside", Some("urn:second"), ""),
        ],
        "{got:?}"
    );
}

#[test]
fn class_ns_defs_resolve_defaults_like_the_emitter() {
    let lowering = lowering_of(
        "package p.q {\n\
             public class Main {\n\
                 public namespace A;\n\
                 private namespace B;\n\
                 internal namespace C;\n\
                 public namespace D = \"urn:d\";\n\
                 public namespace E = make();\n\
                 public namespace F = 42;\n\
                 public function Main() {}\n\
             }\n\
         }",
    );
    let fact = lowering
        .classes
        .iter()
        .find(|c| c.short == "Main")
        .expect("Main fact");
    let got: Vec<(&str, NsDefKind, &str)> = fact
        .ns_defs
        .iter()
        .map(|d| (d.name.as_str(), d.kind, d.uri.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("A", NsDefKind::PackageInternal, "p.q:Main/A"),
            ("B", NsDefKind::PackageInternal, "p.q:Main/private:B"),
            ("C", NsDefKind::PackageInternal, "p.q:Main/p.q:C"),
            ("D", NsDefKind::Namespace, "urn:d"),
        ],
        "{got:?}"
    );
}

#[test]
fn class_ns_defs_default_package_shapes() {
    let lowering = lowering_of(
        "package {\n\
             public class Main {\n\
                 public namespace A;\n\
                 private namespace C;\n\
                 public namespace B = \"urn:x\";\n\
                 public function Main() {}\n\
             }\n\
         }",
    );
    let fact = lowering
        .classes
        .iter()
        .find(|c| c.short == "Main")
        .expect("Main fact");
    let got: Vec<(&str, NsDefKind, &str)> = fact
        .ns_defs
        .iter()
        .map(|d| (d.name.as_str(), d.kind, d.uri.as_str()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("A", NsDefKind::PackageInternal, "Main/A"),
            ("C", NsDefKind::PackageInternal, "Main/private:C"),
            ("B", NsDefKind::Namespace, "urn:x"),
        ],
        "{got:?}"
    );
}

#[test]
fn class_ns_defs_duplicates_and_nested_classes() {
    let lowering = lowering_of(
        "package {\n\
             public class Dup { public namespace A = \"urn:1\"; }\n\
             public class Dup {\n\
                 public namespace A = \"urn:2\";\n\
                 public namespace B = \"urn:3\";\n\
             }\n\
             public class Outer {\n\
                 public class Inner { public namespace N = \"urn:n\"; }\n\
             }\n\
         }",
    );
    let dups: Vec<Vec<String>> = lowering
        .classes
        .iter()
        .filter(|c| c.short == "Dup")
        .map(|c| c.ns_defs.iter().map(|d| d.uri.clone()).collect())
        .collect();
    assert_eq!(
        dups,
        vec![
            vec!["urn:1".to_string()],
            vec!["urn:2".to_string(), "urn:3".to_string()]
        ],
        "{dups:?}"
    );
    let outer = lowering
        .classes
        .iter()
        .find(|c| c.short == "Outer")
        .expect("Outer fact");
    assert!(outer.ns_defs.is_empty(), "nested defs stay out: {outer:?}");
    assert!(
        lowering.classes.iter().all(|c| c.short != "Inner"),
        "nested class gets no fact"
    );
}

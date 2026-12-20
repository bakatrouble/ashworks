//! Static-call receiver edges for sibling classes and resolution of
//! outside-`package` (file-internal) definitions.
//!
//! A sole static-call reference (`Util.make(…)`) is a runtime
//! expression reference like a load or construction: Java evaluates
//! imported programs into the import frame
//! (`FlowAnalyzer.processImports`, `FlowAnalyzer.java:2547-2582`)
//! and transfers runtime unresolved names to `unit.expressions`
//! (`As3Compiler.java:606-609`), so the receiver edges whenever the
//! definition is verified (external prefix, package tables, or the
//! driver catalog over staged siblings). Without that edge the
//! sibling unit drops out of the link closure and the receiver
//! load fails at runtime (`ReferenceError #1065`).

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{DefinitionCatalog, DepKind, Dependency, Resolver};
use std::collections::HashSet;

fn referenced(src: &str, catalog: Option<&dyn DefinitionCatalog>) -> Vec<Dependency> {
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("test.as", &program);
    resolver.referenced_definitions(catalog)
}

fn has_edge(deps: &[Dependency], qname: &str) -> bool {
    deps.iter()
        .any(|d| d.qname == qname && d.kind == DepKind::Expression)
}

#[test]
fn imported_static_receiver_edges_when_catalog_verified() {
    let src = r"
        package {
            import helpers.Util;
            public class Main {
                public function f():void { trace(Util.make()); }
            }
        }
    ";
    let mut catalog = HashSet::new();
    catalog.insert("helpers.Util".to_string());
    let deps = referenced(src, Some(&catalog));
    assert!(
        has_edge(&deps, "helpers.Util"),
        "catalog-verified imported receiver edges: {deps:?}"
    );
    // Catalog-less harvests keep the external-prefix-only rule: an
    // unverified non-external candidate mints no edge.
    let blind = referenced(src, None);
    assert!(
        !has_edge(&blind, "helpers.Util"),
        "unverified imported receiver stays edgeless: {blind:?}"
    );
}

#[test]
fn same_package_and_wildcard_static_receivers_edge_when_verified() {
    let same_pkg = r"
        package {
            public class Main {
                public function f():void { trace(Utils.check()); }
            }
        }
    ";
    let mut catalog = HashSet::new();
    catalog.insert("Utils".to_string());
    let deps = referenced(same_pkg, Some(&catalog));
    assert!(
        has_edge(&deps, "Utils"),
        "same-package sibling receiver edges via catalog: {deps:?}"
    );

    let wildcard = r"
        package {
            import helpers.*;
            public class Main {
                public function f():void { trace(Util.make()); }
            }
        }
    ";
    let mut catalog = HashSet::new();
    catalog.insert("helpers.Util".to_string());
    let deps = referenced(wildcard, Some(&catalog));
    assert!(
        has_edge(&deps, "helpers.Util"),
        "wildcard-imported sibling receiver edges: {deps:?}"
    );
}

#[test]
fn outside_package_base_resolves_against_sibling_catalog() {
    // A file-internal class (`class Derived` outside every package
    // block) extends a same-package sibling from another file: the
    // file scope carries no package, so the bare base resolves in
    // the empty package through the catalog instead of reporting
    // `unresolved base/interface`.
    let src = r#"
        package {
            import flash.display.Sprite;
            public class Main extends Sprite {
                public function Main() {
                    super();
                    var d:Derived = new Derived();
                    trace(d.who());
                }
            }
        }
        class Derived extends Base {
            public function Derived() {}
            public function who():String { return "d"; }
        }
    "#;
    let program = parse(src).expect("fixture parses");
    let mut resolver = Resolver::new();
    resolver.add_source("Main.as", &program);
    let mut catalog = HashSet::new();
    catalog.insert("Base".to_string());
    let resolution = resolver.finish_with_catalog(Some(&catalog), None);
    let errors: Vec<_> = resolution.errors().collect();
    assert!(
        !errors.iter().any(|d| d.message.contains("Base")),
        "outside-package base resolves via catalog: {errors:?}"
    );
}

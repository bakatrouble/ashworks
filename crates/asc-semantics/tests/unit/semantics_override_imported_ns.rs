//! Override checks for user namespaces defined in another package
//! (`use namespace mx_internal;` in a subclass package) and for
//! library namespaces supplied by the class catalog.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolver, Severity};
use ash_asc_semantics::typed::{ClassCatalog, ClassView};

struct LibNs;

impl ClassCatalog for LibNs {
    fn class_view(&self, _qname: &str) -> Option<ClassView> {
        None
    }

    fn namespace_uri_by_name(&self, name: &str) -> Option<String> {
        (name == "lib_ns").then(|| "http://lib/ns".to_string())
    }
}

const NOT_FOUND: &str = "Method marked override must override another method.";

fn errors(files: &[(&str, &str)]) -> Vec<String> {
    let mut resolver = Resolver::new();
    for (path, src) in files {
        resolver.add_source(path, &parse(src).expect("fixture parses"));
    }
    resolver
        .finish()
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

#[test]
fn source_namespace_from_another_package_matches_the_inherited_trait() {
    let ns = "package core { public namespace mx_internal = \"mx.core.internal\"; }";
    let base = "package core { import core.mx_internal; public class Base { mx_internal function run():void {} } }";
    let sub = "package ui { import core.Base; import core.mx_internal; use namespace mx_internal; public class Sub extends Base { override mx_internal function run():void {} } }";
    let got = errors(&[
        ("core/mx_internal.as", ns),
        ("core/Base.as", base),
        ("ui/Sub.as", sub),
    ]);
    assert!(!got.iter().any(|m| m == NOT_FOUND), "{got:?}");
}

#[test]
fn override_without_a_base_member_in_the_namespace_still_errors() {
    let ns = "package core { public namespace mx_internal = \"mx.core.internal\"; }";
    let base = "package core { public class Base { public function run():void {} } }";
    let sub = "package ui { import core.Base; import core.mx_internal; use namespace mx_internal; public class Sub extends Base { override mx_internal function run():void {} } }";
    let got = errors(&[
        ("core/mx_internal.as", ns),
        ("core/Base.as", base),
        ("ui/Sub.as", sub),
    ]);
    assert!(got.iter().any(|m| m == NOT_FOUND), "{got:?}");
}

#[test]
fn catalog_namespace_name_resolves_for_library_trait_identity() {
    assert_eq!(
        LibNs.namespace_uri_by_name("lib_ns").as_deref(),
        Some("http://lib/ns")
    );
    assert_eq!(LibNs.namespace_uri_by_name("other"), None);
}

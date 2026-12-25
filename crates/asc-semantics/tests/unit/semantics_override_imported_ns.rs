//! Override checks for user namespaces resolved through the file's
//! imports: source namespaces defined in other packages (including
//! same-named ones) and library namespaces from the class catalog.

use ash_asc_parser::parser::parse;
use ash_asc_semantics::semantics::{Resolver, Severity};
use ash_asc_semantics::typed::{
    ClassCatalog, ClassView, MemberDetail, NamespaceView, NsKind, SharedTables,
};

const NOT_FOUND: &str = "Method marked override must override another method.";

fn errors(files: &[(&str, &str)]) -> Vec<String> {
    let mut resolver = Resolver::new();
    for (path, src) in files {
        resolver.add_source(path, &parse(src).expect("fixture parses"));
    }
    messages(&resolver.finish())
}

fn messages(resolution: &ash_asc_semantics::semantics::Resolution) -> Vec<String> {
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

const NS_A: &str = "package a { public namespace shared = \"urn:a\"; }";
const NS_B: &str = "package b { public namespace shared = \"urn:b\"; }";
const BASE_A: &str =
    "package a { import a.shared; public class Base { shared function run():void {} } }";

#[test]
fn source_namespace_from_another_package_matches_the_inherited_trait() {
    let sub = "package ui { import a.Base; import a.shared; public class Sub extends Base { override shared function run():void {} } }";
    let got = errors(&[
        ("a/shared.as", NS_A),
        ("a/Base.as", BASE_A),
        ("ui/Sub.as", sub),
    ]);
    assert!(!got.iter().any(|m| m == NOT_FOUND), "{got:?}");
}

#[test]
fn same_named_namespaces_resolve_through_the_explicit_import() {
    let sub_ok = "package ui { import a.Base; import a.shared; public class Sub extends Base { override shared function run():void {} } }";
    let sub_bad = "package ui { import a.Base; import b.shared; public class Sub extends Base { override shared function run():void {} } }";
    let ok = errors(&[
        ("a/shared.as", NS_A),
        ("b/shared.as", NS_B),
        ("a/Base.as", BASE_A),
        ("ui/Sub.as", sub_ok),
    ]);
    assert!(!ok.iter().any(|m| m == NOT_FOUND), "{ok:?}");
    let bad = errors(&[
        ("a/shared.as", NS_A),
        ("b/shared.as", NS_B),
        ("a/Base.as", BASE_A),
        ("ui/Sub.as", sub_bad),
    ]);
    assert!(bad.iter().any(|m| m == NOT_FOUND), "{bad:?}");
}

#[test]
fn override_without_a_base_member_in_the_namespace_still_errors() {
    let base = "package a { public class Base { public function run():void {} } }";
    let sub = "package ui { import a.Base; import a.shared; public class Sub extends Base { override shared function run():void {} } }";
    let got = errors(&[
        ("a/shared.as", NS_A),
        ("a/Base.as", base),
        ("ui/Sub.as", sub),
    ]);
    assert!(got.iter().any(|m| m == NOT_FOUND), "{got:?}");
}

struct Lib(SharedTables);

impl ClassCatalog for Lib {
    fn class_view(&self, qname: &str) -> Option<ClassView> {
        self.0.class_view(qname)
    }

    fn namespace_uri(&self, qname: &str) -> Option<String> {
        (qname == "lib.lib_ns").then(|| "http://lib/ns".to_string())
    }
}

#[test]
fn library_namespace_imported_by_qualified_name_matches_catalog_traits() {
    let mut tables = SharedTables::new();
    tables.insert(ClassView {
        qname: "lib.Base".to_string(),
        base: None,
        interfaces: vec![],
        members: vec!["run".to_string()],
        member_details: vec![MemberDetail {
            name: "run".to_string(),
            namespaces: vec![NamespaceView {
                kind: NsKind::Custom,
                uri: "http://lib/ns".to_string(),
            }],
            has_get: false,
            has_set: false,
            has_method: true,
            is_static: false,
            is_const: false,
            is_final: false,
            is_data: false,
            param_types: Vec::new(),
            value_type: None,
            init_null: false,
            attr_words: Vec::new(),
            is_class: false,
        }],
        is_interface: false,
        is_final: false,
        is_dynamic: true,
        partial_traits: false,
    });
    let src = "package p { import lib.Base; import lib.lib_ns; public class Sub extends Base { override lib_ns function run():void {} } }";
    let mut resolver = Resolver::new();
    resolver.add_source("p/Sub.as", &parse(src).expect("fixture parses"));
    let got = messages(&resolver.finish_with_catalog(None, Some(&Lib(tables))));
    assert!(!got.iter().any(|m| m == NOT_FOUND), "{got:?}");
}

#[test]
fn wildcard_imported_source_namespace_resolves_through_its_definition() {
    let sub = "package ui { import a.*; public class Sub extends Base { override shared function run():void {} } }";
    let sub = sub.replace("extends Base", "extends a.Base");
    let got = errors(&[
        ("a/shared.as", NS_A),
        ("a/Base.as", BASE_A),
        ("ui/Sub.as", &sub),
    ]);
    assert!(!got.iter().any(|m| m == NOT_FOUND), "{got:?}");
}

#[test]
fn wildcard_does_not_pick_a_namespace_from_an_unimported_package() {
    let sub = "package ui { import b.*; public class Sub extends a.Base { override shared function run():void {} } }";
    let got = errors(&[
        ("a/shared.as", NS_A),
        ("b/shared.as", NS_B),
        ("a/Base.as", BASE_A),
        ("ui/Sub.as", sub),
    ]);
    assert!(got.iter().any(|m| m == NOT_FOUND), "{got:?}");
}

//! Cross-file inheritance through a sibling source unit (public API only).
//!
//! `class N extends Base3` with `Base3.as` on the source path: the bare
//! member `q` declared in `Base3` must resolve through the member tables
//! (the reference compiles it), while a name no class in the chain declares
//! keeps its strict error. Source-defined ancestors answer from their own
//! parsed class table; SWC-only tables cannot see them.

use ash_asc_semantics::semantics::Resolver;
use ash_asc_semantics::typed::ClassCatalog as _;
use ash_resolve::SymbolTable;
use ash_resolve::resolve::{AbcCache, AbcMemberTables, SymbolCatalog};

const BASE_SRC: &str =
    "package {\npublic class Base3 {\npublic var q:int = 2;\npublic function run():void {}\n}\n}\n";

/// Writes `Base3.as` into a fresh scratch directory and returns its path.
fn base_unit(tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("flex-sibling-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Base3.as");
    std::fs::write(&path, BASE_SRC).unwrap();
    path.to_string_lossy().into_owned()
}

fn resolve_child(body: &str, base_path: &str) -> Vec<String> {
    let child = format!(
        "package {{\npublic class N extends Base3 {{\npublic function N() {{\n{body}\n}}\n}}\n}}\n"
    );
    let program = ash_asc_parser::parser::parse(&child).unwrap();
    let mut symbols = SymbolTable::default();
    symbols.define_str("Base3", base_path);
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let mut resolver = Resolver::new();
    // Strict mode: undefined-load errors are static-semantics-gated
    // (`-strict=false` suppresses them, dynamic lookup instead).
    resolver.set_strict(true);
    resolver.add_source("N.as", &program);
    let catalog = SymbolCatalog::new(&symbols);
    let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
    resolution
        .errors()
        .map(|diag| diag.message.clone())
        .collect()
}

#[test]
fn sibling_base_view_carries_declared_members() {
    let base = base_unit("view");
    let mut symbols = SymbolTable::default();
    symbols.define_str("Base3", &base);
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let view = tables
        .resolve_class(None, "Base3")
        .expect("sibling source unit resolves to a class view");
    for member in ["q", "run"] {
        assert!(
            view.members.iter().any(|m| m == member),
            "Base3 view must carry `{member}` (got {:?})",
            view.members
        );
    }
}

#[test]
fn inherited_bare_name_from_sibling_base_resolves() {
    let base = base_unit("bare");
    let errors = resolve_child("trace(q); run();", &base);
    assert!(
        errors.is_empty(),
        "inherited names must resolve: {errors:?}"
    );
}

#[test]
fn unknown_bare_name_through_sibling_base_still_errors() {
    let base = base_unit("unknown");
    let errors = resolve_child("trace(nope);", &base);
    assert!(
        errors
            .iter()
            .any(|m| m == "Access of undefined property nope."),
        "unknown name must keep its strict error: {errors:?}"
    );
}

/// Writes a sibling interface chain (`IMid extends IBase`) and returns the
/// `(IMid, IBase)` paths.
fn interface_chain(tag: &str) -> (String, String) {
    let dir = std::env::temp_dir().join(format!("flex-sibling-iface-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let base = dir.join("IBase.as");
    let mid = dir.join("IMid.as");
    std::fs::write(
        &base,
        "package {\npublic interface IBase {\nfunction base():String;\n}\n}\n",
    )
    .unwrap();
    std::fs::write(
        &mid,
        "package {\npublic interface IMid extends IBase {\nfunction getName():String;\n}\n}\n",
    )
    .unwrap();
    (
        mid.to_string_lossy().into_owned(),
        base.to_string_lossy().into_owned(),
    )
}

#[test]
fn method_inherited_through_sibling_interface_resolves() {
    let (mid, base) = interface_chain("typed");
    let body = "package {\npublic class U {\npublic function u():void {\nvar x:IMid = null;\ntrace(x.getName() + x.base());\n}\n}\n}\n";
    let program = ash_asc_parser::parser::parse(body).unwrap();
    let mut symbols = SymbolTable::default();
    symbols.define_str("IMid", &mid);
    symbols.define_str("IBase", &base);
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let mut resolver = Resolver::new();
    resolver.add_source("U.as", &program);
    let catalog = SymbolCatalog::new(&symbols);
    let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
    let errors: Vec<&str> = resolution.errors().map(|d| d.message.as_str()).collect();
    assert!(
        errors.is_empty(),
        "method through sibling interface chain must resolve: {errors:?}"
    );
}

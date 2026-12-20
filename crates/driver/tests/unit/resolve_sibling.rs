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

/// Writes a packaged base `obj/MenuButton.as` (declaring `frame1`
/// only when `base_frame1`) plus a default-package timeline
/// `MenuButton.as` (always declaring `frame1`) under a fresh scratch
/// directory; returns the directory path.
fn menu_button_tree(tag: &str, base_frame1: bool) -> String {
    let dir = std::env::temp_dir().join(format!("flex-sibling-mb-{tag}-{}", std::process::id()));
    let obj = dir.join("obj");
    std::fs::create_dir_all(&obj).unwrap();
    let frame1 = if base_frame1 {
        "public function frame1():void {}\n"
    } else {
        ""
    };
    std::fs::write(
        obj.join("MenuButton.as"),
        format!("package obj {{\npublic class MenuButton {{\n{frame1}}}\n}}\n"),
    )
    .unwrap();
    std::fs::write(
        dir.join("MenuButton.as"),
        "package {\npublic class MenuButton {\npublic function frame1():void {}\n}\n}\n",
    )
    .unwrap();
    dir.to_string_lossy().into_owned()
}

/// Resolves `Sub extends obj.MenuButton` (declaring an unmarked
/// `frame1`) against the sourcepath `dirs`, with the default-package
/// timeline class from `timeline_path` staged in the symbol table
/// and the packaged base deliberately unregistered — the shape the
/// reference compiles by pulling `obj/MenuButton.as` off the source
/// path during `resolveInheritance` (`findDefinition`,
/// `CompilerAPI.java:3230-3268`).
fn resolve_sub(dirs: &[String], timeline_path: &str) -> Vec<String> {
    let sub = "package {\nimport obj.MenuButton;\npublic class Sub extends obj.MenuButton {\npublic function frame1():void {}\n}\n}\n";
    let program = ash_asc_parser::parser::parse(sub).unwrap();
    let mut symbols = SymbolTable::default();
    symbols.define_str("MenuButton", timeline_path);
    let sp = ash_resolve::SourcePath::from_directories(dirs.to_vec(), true);
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache).with_source_path(Some(&sp));
    let catalog = SymbolCatalog::with_source_path(&symbols, Some(&sp));
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("Sub.as", &program);
    let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
    resolution
        .errors()
        .map(|diag| diag.message.clone())
        .collect()
}

#[test]
fn packaged_base_from_sourcepath_wins_over_default_package_timeline_class() {
    // The staged default-package timeline `MenuButton` declares
    // `frame1`, the packaged base does not: the qualified base name
    // must land on `obj.MenuButton`, so no override is required.
    let plain = menu_button_tree("plain", false);
    let timeline = format!("{plain}/MenuButton.as");
    let errors = resolve_sub(&[plain], &timeline);
    assert!(
        errors.is_empty(),
        "qualified base must resolve to the packaged sourcepath class: {errors:?}"
    );
}

#[test]
fn sourcepath_first_entry_wins_for_packaged_base() {
    // Java `SourcePath.findFile` (`SourcePath.java:146-163`): the
    // first directory containing `obj/MenuButton.as` wins. When that
    // file declares `frame1`, the unmarked override errors exactly
    // as reference `mxmlc` reports it; reversed, the base has no
    // `frame1` and the subclass compiles.
    let framed = menu_button_tree("framed", true);
    let plain = menu_button_tree("plain2", false);
    let timeline = format!("{plain}/MenuButton.as");
    let errors = resolve_sub(&[framed.clone(), plain.clone()], &timeline);
    assert!(
        errors
            .iter()
            .any(|m| m.contains("Overriding a function that is not marked for override.")),
        "first-entry base declaring frame1 must require the override marker: {errors:?}"
    );
    let errors = resolve_sub(&[plain, framed], &timeline);
    assert!(
        errors.is_empty(),
        "first-entry base without frame1 must compile clean: {errors:?}"
    );
}

#[test]
fn packaged_base_resolves_when_local_class_shadows_import_name() {
    // Timeline shape: the default-package class `MenuButton`
    // extends `obj.MenuButton` and imports it — the local class
    // declaration shadows the import binding for the bare name, but
    // the qualified base still resolves to the packaged sourcepath
    // definition (reference `mxmlc` compiles this file), and its
    // `frame1` needs no override marker.
    let plain = menu_button_tree("shadow", false);
    let src = "package {\nimport obj.MenuButton;\npublic class MenuButton extends obj.MenuButton {\npublic function frame1():void {}\n}\n}\n";
    let program = ash_asc_parser::parser::parse(src).unwrap();
    let symbols = SymbolTable::default();
    let sp = ash_resolve::SourcePath::from_directories(vec![plain], true);
    let cache = AbcCache::new();
    let tables = AbcMemberTables::new(symbols.snapshot_arc(), &cache).with_source_path(Some(&sp));
    let catalog = SymbolCatalog::with_source_path(&symbols, Some(&sp));
    let mut resolver = Resolver::new();
    resolver.set_strict(true);
    resolver.add_source("MenuButton.as", &program);
    let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
    let errors: Vec<String> = resolution
        .errors()
        .map(|diag| diag.message.clone())
        .collect();
    assert!(
        errors.is_empty(),
        "qualified packaged base must resolve despite the shadowed import: {errors:?}"
    );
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

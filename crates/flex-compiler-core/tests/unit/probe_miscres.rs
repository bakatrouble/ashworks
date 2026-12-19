//! Java probe adaptation for `mr-graph-probe`:
//! `DependencyGraph.addDependency` duplicate-edge handling as the
//! port carries it on `CompilationUnit` (`unit.rs:205-227`), and
//! the `MimeMappings.findExtension` first-entry/string arms
//! (`MimeMappings.java:53-77,237-253`) the probe drives through
//! `getExtension` after installing thread-local mappings.
//!
//! Already covered elsewhere and not repeated: the
//! `mime_extension` table head (`sourcepath_resolve`), the
//! extension-to-MIME direction (`probe_resid`), `SourcePath`
//! resolution and its caches (`sourcepath_resolve`), and the
//! `MultiName` promotion cache (`probe_as3type`). The probe's
//! graph `Vertex`/`Edge` identity arms, `Trace`-gated resolvers and
//! `Digest` unsupported-algorithm arm have no Rust surface —
//! recorded in `docs/workflow/probe-adaptation.md`.

use flex_compiler_core::{CompilationUnit, Source, mime_extension};

#[test]
fn compilation_unit_dependencies_dedup_and_accumulate_kinds() {
    // Java: `DependencyGraph.addDependency` funnels repeated edges
    // through the vertex maps (`DependencyGraph.java:110-127` in
    // the flex graph), and the `CompilationUnit` per-category sets
    // (`inheritance`/`namespaces`/`types`/`expressions`) are
    // independent, so one name used in several categories is one
    // dependency carrying every category. The port folds that into
    // `add_dependency`/`add_dependency_kinded` (`unit.rs:205-227`):
    // a repeat add records once, and later classified adds append
    // their kind code to the stored set string.
    let source = Source::root("Main.as", "text/as");
    let mut unit = CompilationUnit::for_source(&source);
    unit.deps.add(flex_ids::QName::parse_any("some.Dep"));
    unit.deps.add(flex_ids::QName::parse_any("some.Dep"));
    assert_eq!(
        unit.deps
            .names()
            .map(|qname| qname.dotted().to_string())
            .collect::<Vec<_>>(),
        ["some.Dep"]
    );
    assert_eq!(
        unit.deps
            .list
            .iter()
            .map(|dep| dep.kind.to_code_string())
            .collect::<Vec<_>>(),
        [""]
    );
    unit.deps.add_kinded(
        flex_ids::QName::parse_any("some.Dep"),
        flex_ids::DepKinds::from_codes("e"),
    );
    unit.deps.add_kinded(
        flex_ids::QName::parse_any("some.Dep"),
        flex_ids::DepKinds::from_codes("i"),
    );
    unit.deps.add_kinded(
        flex_ids::QName::parse_any("some.Dep"),
        flex_ids::DepKinds::from_codes("e"),
    );
    assert_eq!(
        unit.deps
            .names()
            .map(|qname| qname.dotted().to_string())
            .collect::<Vec<_>>(),
        ["some.Dep"]
    );
    assert_eq!(
        unit.deps
            .list
            .iter()
            .map(|dep| dep.kind.to_code_string())
            .collect::<Vec<_>>(),
        ["ie"]
    );
    unit.deps.add_kinded(
        flex_ids::QName::parse_any("other.Dep"),
        flex_ids::DepKinds::from_codes("n"),
    );
    assert_eq!(
        unit.deps
            .names()
            .map(|qname| qname.dotted().to_string())
            .collect::<Vec<_>>(),
        ["some.Dep", "other.Dep"]
    );
    assert_eq!(
        unit.deps
            .list
            .iter()
            .map(|dep| dep.kind.to_code_string())
            .collect::<Vec<_>>(),
        ["ie", "n"]
    );
}

#[test]
fn mime_extension_returns_first_registered_extension() {
    // `MimeMappings.findExtension` (`MimeMappings.java:237-253`):
    // array-valued registrations answer their `[0]` entry, string
    // registrations the string itself. The probe drives the string
    // arm (`application/x-shockwave-flash` -> `.swf`) and the
    // array arm; the ctor table (`:53-77`) registers
    // `image/jpeg`/`image/jpg` as `.jpg` first,
    // `image/svg` as `.svg` first and `image/tiff` as `.tiff` first.
    // (`sourcepath_resolve` already pins `.as`/`.mxml`/`.abc` and
    // the unmapped `text/plain`; those are not repeated here.)
    assert_eq!(
        mime_extension("application/x-shockwave-flash"),
        Some(".swf")
    );
    assert_eq!(mime_extension("image/jpg"), Some(".jpg"));
    assert_eq!(mime_extension("image/svg"), Some(".svg"));
    assert_eq!(mime_extension("image/tiff"), Some(".tiff"));
}

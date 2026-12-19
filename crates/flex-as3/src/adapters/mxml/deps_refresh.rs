//! Per-use dependency refresh for MXML `generate`: the parse1
//! script-import hints survive only when the generated AS3 actually
//! references the name (the reference link never pulls an unused
//! import's subtree); generate-added edges (resolved component
//! classes, watcher util, styles/FlexInit frame edges) always stay.

use flex_resolve::{CompilationUnit, SymbolTable};

/// MXML `generate` entry: computes the generate-added keep edges
/// (resolved component classes, watcher util, styles/FlexInit frame
/// edges) from the generated code shape, then refreshes.
#[expect(
    clippy::too_many_arguments,
    reason = "flat refresh inputs mirroring the generate call site"
)]
pub(super) fn refresh_mxml_dependencies(
    unit: &mut CompilationUnit,
    program: &asc_frontend::ast::Program,
    source_name: &str,
    symbols: &SymbolTable,
    source_path: Option<&flex_resolve::SourcePath>,
    is_package_function: &dyn Fn(&str) -> bool,
    resolved: &std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    generated_code: &str,
    has_bindings: bool,
    package: &str,
    class: &str,
    root_class: &str,
) {
    let mut keep_extra: Vec<String> = match resolved.lock() {
        Ok(classes) => classes.clone(),
        Err(_) => Vec::new(),
    };
    // Watcher keep-edge from the generation event
    // (`DataBindingExtension.java:153-160`), not the emitted text.
    if has_bindings {
        keep_extra.push(flex_prelink::codegen::watcher_setup_class(package, class));
    }
    if generated_code.contains(&format!("[Frame(extraClass=\"_{root_class}_FlexInit\")]")) {
        keep_extra.push(flex_prelink::codegen::styles_class(root_class));
        keep_extra.push(flex_prelink::codegen::flex_init_class(root_class));
    }
    // `[Event(type=…)]` / `[Style(type=…)]` metadata embedded from
    // `<fx:Metadata>` names expression deps in the generated AS
    // analysis (`SyntaxTreeEvaluator.java:488-495`;
    // `StyleEvaluator.java:75-78`); the refresh below would
    // otherwise drop them as unreferenced by the AST walk.
    // Unresolved MultiNames drop silently (`CompilerAPI.java:3766-3777`);
    // `TypeTable` primitive names resolve (`TypeTable.java:87-103`).
    {
        use asc_frontend::semantics::DefinitionCatalog as _;
        let catalog = flex_resolve::resolve::SymbolCatalog::with_source_path(symbols, source_path);
        for dep in flex_prelink::codegen::scrape_metadata_type_deps(generated_code) {
            if flex_resolve::resolve::is_external_qname(&dep)
                || flex_resolve::resolve::is_primitive_type_name(&dep)
                || catalog.has_definition(&dep)
            {
                unit.deps.add_kinded(
                    flex_ids::QName::parse_any(&dep),
                    flex_ids::DepKinds::EXPRESSION,
                );
                keep_extra.push(dep);
            }
        }
    }
    refresh_dependencies(
        unit,
        program,
        source_name,
        symbols,
        source_path,
        &keep_extra,
        is_package_function,
    );
}

/// Refresh `unit` dependencies over the generated program:
/// drops stale wildcard specs and unreferenced import hints, keeps
/// `keep_extra` edges, adds exactly the referenced QNames.
/// `is_package_function(qname)` mirrors the ASC analyze filter
/// (expression-kind package functions are not link deps).
pub(super) fn refresh_dependencies(
    unit: &mut CompilationUnit,
    program: &asc_frontend::ast::Program,
    source_name: &str,
    symbols: &SymbolTable,
    source_path: Option<&flex_resolve::SourcePath>,
    keep_extra: &[String],
    is_package_function: &dyn Fn(&str) -> bool,
) {
    // Fuse the source path like the ASC adapter and the metadata-dep
    // scrape above: a bare same-package sibling reference (`Helper`
    // with no import) records its dependency edge here, which is
    // what the driver's missing-source pull (`findDefinition`,
    // `CompilerAPI.java:3230-3268`) stages the file from.
    let catalog = flex_resolve::resolve::SymbolCatalog::with_source_path(symbols, source_path);
    let used_deps: Vec<_> =
        flex_resolve::resolve::asc_dependency_qnames(program, source_name, Some(&catalog), true)
            .into_iter()
            .filter(|dep| {
                dep.kind != asc_frontend::semantics::DepKind::Expression
                    || !is_package_function(&dep.qname)
            })
            .collect();
    let mut keep: std::collections::HashSet<flex_ids::QName> = used_deps
        .iter()
        .map(|dep| flex_ids::QName::parse_any(&dep.qname))
        .collect();
    keep.extend(
        keep_extra
            .iter()
            .map(|extra| flex_ids::QName::parse_any(extra)),
    );
    unit.deps.retain(|dep| {
        !flex_resolve::resolve::is_wildcard_spec(&dep.to_string()) && keep.contains(dep)
    });
    for dep in used_deps {
        unit.deps.add_kinded(
            flex_ids::QName::parse_any(&dep.qname),
            flex_ids::DepKinds::from_codes(dep.kind.code()),
        );
    }
}

//! Resolver run over the generated program against the catalog.

use super::provable_families;
use ash_resolve::Source;

pub(super) fn run_generated_resolver(
    source: &Source,
    program: &ash_asc_parser::ast::Program,
    symbols: &ash_resolve::SymbolTable,
    abc: &ash_resolve::resolve::AbcCache,
    strict: bool,
    strip_trace: bool,
    source_path: Option<&ash_resolve::SourcePath>,
) -> (
    ash_asc_semantics::semantics::Resolution,
    bool,
    std::collections::HashSet<String>,
) {
    // Under omit-trace the reference drops bare `trace(...)`
    // statements before analysis (`NodeFactory.callExpression`
    // with `omitTrace`), so Script trace arguments stay silent.
    let mut stripped;
    let program = if strip_trace {
        stripped = program.clone();
        super::super::asc::strip_trace::strip_trace_statements(&mut stripped);
        &stripped
    } else {
        program
    };
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    resolver.set_strict(strict);
    // Generated classes wildcard-import the player/framework packages;
    // the reference ASC resolves those against the real package
    // tables, so bare script loads must consult the catalog instead
    // of the open-world wildcard shortcut.
    resolver.set_wildcard_strict(true);
    resolver.set_generated(true);
    let scoped = crate::asc_lower::host_scope_program(program);
    resolver.add_source(&source.name, &scoped);
    // Thin configs (no SWC seeds, hermetic driver tests) provision
    // the same factory stubs as the ASC adapter (`adapters/asc/
    // symbols.rs`): catalog-completeness diagnostics stay silent
    // there, exactly like the plain-AS path — the reference resolves
    // them against the real SWC context. Coercion and
    // inherited-conflict diagnostics still surface.
    let augmented = super::super::asc::augmented_symbols(symbols);
    let has_swc_seeds = symbols
        .definitions()
        .values()
        .any(|source| source.to_ascii_lowercase().ends_with(".swc"));
    let thin = !has_swc_seeds;
    let catalog_symbols = augmented.as_ref().unwrap_or(symbols);
    let catalog =
        ash_resolve::resolve::SymbolCatalog::with_source_path(catalog_symbols, source_path);
    let tables = ash_resolve::resolve::AbcMemberTables::new(catalog_symbols.snapshot_arc(), abc);
    let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
    (resolution, thin, provable_families(symbols))
}

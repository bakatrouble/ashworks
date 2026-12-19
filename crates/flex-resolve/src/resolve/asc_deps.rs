//! Per-use ASC dependency QNames over one parsed program.
//!
//! Extracted from `flex-compiler-core`'s `adapters` module in the
//! FLEX-289 split so the prelink harvest and the ASC/MXML adapters
//! share one implementation below the driver.

/// Per-use dependency QNames over one ASC tree: exactly the definitions
/// actually referenced (imports/package/global/catalog via the trait
/// boundary), never wildcard specs; kinds use the unit `i`/`n`/`s`/`e`
/// codes. Callers additionally merge `program_dependencies` (the
/// declarative `i`/`s` skeleton half).
#[must_use]
pub fn asc_dependency_qnames(
    program: &asc_frontend::ast::Program,
    source_name: &str,
    catalog: Option<&dyn asc_frontend::semantics::DefinitionCatalog>,
    generated: bool,
) -> Vec<asc_frontend::semantics::Dependency> {
    let mut resolver = asc_frontend::semantics::Resolver::new();
    resolver.set_generated(generated);
    resolver.add_source(source_name, program);
    let mut out: Vec<asc_frontend::semantics::Dependency> = Vec::new();
    for dep in resolver.referenced_definitions(catalog) {
        // Belt and braces: the resolver never emits wildcard specs, but the
        // link-side package expansion keys off them — never let one through.
        if crate::resolve::is_wildcard_spec(&dep.qname) {
            continue;
        }
        if !out
            .iter()
            .any(|seen| seen.qname == dep.qname && seen.kind == dep.kind)
        {
            out.push(dep);
        }
    }
    out
}

//! `AscAdapter::parse1` body (split from `mod.rs` for the layout
//! cap and slice-2 parallelism): the sequential implementation,
//! shared verbatim by the trait `parse1` and the `parse1_batch`
//! hook. Takes the symbol table read-only — the one change the
//! batch path needs; sequential `parse1` only ever read it too.

use super::AscAdapter;
use super::check_class_filename;
use super::strip_trace::strip_trace_statements;
use super::symbols::{collect_stmt_def, harvest_multi_names, pkg_name_opt};
use crate::adapters::asc_dependency_qnames;
use crate::{CompilationUnit, Source, Stage};

impl AscAdapter {
    /// Sequential parse1 effects for one unit against a read-only
    /// symbol snapshot (see module doc).
    pub(super) fn parse1_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &crate::SymbolTable,
    ) -> Result<(), crate::CompileError> {
        let program =
            crate::adapters::parse_asc_with(source, Stage::Parse1, &self.defines, self.memo())?;
        check_class_filename(source, &program)?;
        // QNames + per-use dependencies straight from the real tree (mirrors
        // `resolveInheritance` input: `findInheritance` over parse1 output).
        // Definitions only from the declaration walk — dependencies come
        // from name resolution below, never raw import specs (a bare
        // `import mx.controls.*` would otherwise pull the whole package at
        // link time).
        for pkg in &program.packages {
            let package = pkg.name.clone().unwrap_or_default();
            for item in &pkg.items {
                if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                    collect_stmt_def(pkg_name_opt(&package), stmt, unit);
                }
            }
        }
        for stmt in &program.statements {
            collect_stmt_def(None, stmt, unit);
        }
        // Forward-reference census for the driver's placeholder fill.
        unit.defined_classes = abc::emitter::refs::defined_classes(&program);
        unit.referenced_names = abc::emitter::refs::referenced_names(&program);
        unit.implements_interfaces = crate::implements::implements_interfaces(&program);
        unit.class_census = abc::emitter::class_census(&program);
        let catalog =
            crate::resolve::SymbolCatalog::with_source_path(symbols, self.source_path.as_ref());
        // Mirror the reference parse tree (`NodeFactory` drops bare
        // `trace(…)` at parse time under omit-trace): stripped
        // references record no dependency edge here either.
        let mut stripped;
        let dep_program: &asc_frontend::ast::Program = if self.omit_trace_statements && !self.debug
        {
            stripped = (*program).clone();
            strip_trace_statements(&mut stripped);
            &stripped
        } else {
            &program
        };
        for dep in asc_dependency_qnames(dep_program, &source.name, Some(&catalog)) {
            if !self.is_package_function_dep(&dep, symbols) {
                unit.add_dependency_kinded(dep.qname, dep.kind.code());
            }
        }
        // Unresolved inheritance MultiNames for the driver's
        // `resolveInheritance` phase (parse1 transfer,
        // `As3Compiler.java:418-424`; promotion in the driver).
        {
            use asc_frontend::semantics::DepKind;
            let mut harvest = asc_frontend::semantics::Resolver::new();
            harvest.add_source(&source.name, &program);
            harvest_multi_names(&harvest, unit, &[DepKind::Inheritance]);
        }
        // `[ResourceBundle("…")]` / `[Mixin]` metadata feed the PreLink
        // resource-bundle and mixin lists (mirrors `SyntaxTreeEvaluator`
        // populating `resourceBundleHistory` / `mixins`). The AST drops
        // metadata, so the source text is scraped directly.
        if let Ok(text) = source.load_text() {
            for name in crate::codegen::scrape_resource_bundles(&text) {
                unit.add_resource_bundle(name);
            }
            for name in crate::codegen::scrape_mixins(&text) {
                unit.add_mixin(name);
            }
            // `[Event(type=…)]` / `[Style(type=…)]` /
            // `[ArrayElementType(…)]` / `[InstanceType(…)]` type names
            // are expression deps (`SyntaxTreeEvaluator.java:
            // 356-366,462-472,488-495`; `StyleEvaluator.java:75-78`).
            // Unresolved MultiNames are dropped silently in Java
            // (`CompilerAPI.java:3766-3777`, resolveExpression), so only
            // keep names the catalog or external prefixes know, plus
            // `TypeTable` primitive names (`TypeTable.java:87-103`)
            // that resolve without a catalog definition; a dangling
            // metadata type never becomes a link error.
            {
                use asc_frontend::semantics::DefinitionCatalog as _;
                for name in crate::codegen::scrape_metadata_type_deps(&text) {
                    if crate::resolve::is_external_qname(&name)
                        || crate::resolve::is_primitive_type_name(&name)
                        || catalog.has_definition(&name)
                    {
                        unit.add_dependency_kinded(name, "e");
                    }
                }
            }
        }
        unit.context
            .set("asc.classes", unit.definitions.len().to_string());
        Ok(())
    }
}

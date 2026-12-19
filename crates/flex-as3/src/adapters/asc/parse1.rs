//! `AscAdapter::parse1` body (split from `mod.rs` for the layout
//! cap and slice-2 parallelism): the sequential implementation,
//! shared verbatim by the trait `parse1` and the `parse1_batch`
//! hook. Takes the symbol table read-only — the one change the
//! batch path needs; sequential `parse1` only ever read it too.
//!
//! Slice 12 split: `parse1_prepare_with` is catalog-free
//! (syntax, definitions, censuses, inheritance harvest,
//! resource/mixin scrape) and returns the stripped dependency
//! program as the two-phase payload; `parse1_tail_with` holds
//! every catalog read (dependency census against the live
//! catalog, package-function probe, metadata-type gate).
//! `parse1_with` composes prepare+tail, so serial and batch1
//! behavior are unchanged.

use super::AscAdapter;
use super::check_class_filename;
use super::strip_trace::strip_trace_statements;
use super::symbols::{collect_stmt_def, harvest_multi_names, pkg_name_opt};
use flex_resolve::resolve::asc_dependency_qnames;
use flex_resolve::{CompilationUnit, Source, Stage};

impl AscAdapter {
    /// Sequential parse1 effects for one unit against a read-only
    /// symbol snapshot (see module doc): prepare, then tail.
    pub(super) fn parse1_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &flex_resolve::SymbolTable,
    ) -> Result<(), flex_resolve::CompileError> {
        let dep_program = self.parse1_prepare_with(source, unit)?;
        self.parse1_tail_with(source, unit, symbols, &dep_program);
        Ok(())
    }

    /// Catalog-free parse1 half: everything that does not read
    /// the symbol table. Returns the (possibly trace-stripped)
    /// dependency program for the tail's census.
    pub(super) fn parse1_prepare_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
    ) -> Result<asc_frontend::ast::Program, flex_resolve::CompileError> {
        let program =
            crate::adapters::parse_asc_with(source, Stage::Parse1, &self.defines, self.memo())?;
        check_class_filename(source, &program)?;
        // Files spliced in by `include "…"` belong to this unit (the
        // reference records them via `Source.addFileIncludes`,
        // `SyntaxTreeEvaluator.java:178`); PreLink staging consults
        // this set so an included file whose definitions the expanded
        // tree references is never re-staged as its own unit.
        if let Ok(text) = crate::adapters::source_text::load_asc_text(source) {
            unit.file_includes = super::included_file_paths(source, &text);
        }
        // QNames + per-use dependencies straight from the real tree (mirrors
        // `resolveInheritance` input: `findInheritance` over parse1 output).
        // Definitions only from the declaration walk — dependencies come
        // from name resolution in the tail, never raw import specs (a bare
        // `import mx.controls.*` would otherwise pull the whole package at
        // link time).
        for pkg in &program.packages {
            let package = pkg.name.unwrap_or_default();
            for item in &pkg.items {
                if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                    collect_stmt_def(pkg_name_opt(&package), stmt, unit);
                }
            }
        }
        for stmt in &program.statements {
            collect_stmt_def(None, stmt, unit);
        }
        // The forward-reference census (defined/referenced) fills
        // from the harvest lowering below (FLEX-341 facts).
        unit.deps.implements = flex_resolve::implements::implements_interfaces(&program);
        // Mirror the reference parse tree (`NodeFactory` drops bare
        // `trace(…)` at parse time under omit-trace): stripped
        // references record no dependency edge in the tail either.
        // Memoized parse returns a shared tree (slice 6): the
        // payload clone is the one deep copy prepare owns.
        let mut dep_program = (*program).clone();
        if self.omit_trace_statements && !self.debug {
            strip_trace_statements(&mut dep_program);
        }
        // Unresolved inheritance MultiNames for the driver's
        // `resolveInheritance` phase (parse1 transfer,
        // `As3Compiler.java:418-424`; promotion in the driver).
        {
            use asc_frontend::semantics::DepKind;
            let mut harvest = asc_frontend::semantics::Resolver::new();
            harvest.add_source(&source.name, &program);
            // Name censuses from the same collection (FLEX-330
            // class census; FLEX-341 defined/referenced facts;
            // packaged definitions only).
            let lowering = harvest.lowering(None, None);
            unit.defs
                .replace_defined_classes(abc::emitter::defined_classes_from_facts(
                    &lowering.classes,
                ));
            unit.deps.referenced = lowering.referenced.iter().copied().collect();
            unit.class_census = abc::emitter::class_census_from_facts(&lowering.classes);
            harvest_multi_names(&harvest, unit, &[DepKind::Inheritance]);
        }
        // `[ResourceBundle("…")]` / `[Mixin]` metadata feed the PreLink
        // resource-bundle and mixin lists (mirrors `SyntaxTreeEvaluator`
        // populating `resourceBundleHistory` / `mixins`). The AST drops
        // metadata, so the source text is scraped directly.
        if let Ok(text) = source.load_text() {
            for name in flex_prelink::codegen::scrape_resource_bundles(&text) {
                unit.assets
                    .add_resource_bundle(flex_ids::QName::from_parts("", &name));
            }
            for name in flex_prelink::codegen::scrape_mixins(&text) {
                unit.defs.add_mixin(flex_ids::QName::parse_any(&name));
            }
            for (id, handler) in flex_prelink::codegen::scrape_license_reqs(&text) {
                unit.assets
                    .add_license_req(id, flex_ids::QName::parse_any(&handler));
            }
        }
        unit.context
            .set("asc.classes", unit.defs.definitions().count().to_string());
        Ok(dep_program)
    }

    /// Catalog-dependent parse1 tail: dependency census against
    /// the live catalog plus the metadata-type gate. Runs
    /// serially in batch2 two-phase replay, immediately, in
    /// the sequential and batch1 compositions above.
    pub(super) fn parse1_tail_with(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &flex_resolve::SymbolTable,
        dep_program: &asc_frontend::ast::Program,
    ) {
        let catalog = flex_resolve::resolve::SymbolCatalog::with_source_path(
            symbols,
            self.source_path.as_ref(),
        );
        for dep in asc_dependency_qnames(
            dep_program,
            &source.name,
            Some(&catalog),
            source.is_generated(),
        ) {
            if !self.is_package_function_dep(&dep, symbols) {
                unit.deps.add_kinded(
                    flex_ids::QName::parse_any(&dep.qname),
                    flex_ids::DepKinds::from_codes(dep.kind.code()),
                );
            }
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
        if let Ok(text) = source.load_text() {
            use asc_frontend::semantics::DefinitionCatalog as _;
            for name in flex_prelink::codegen::scrape_metadata_type_deps(&text) {
                if flex_resolve::resolve::is_external_qname(&name)
                    || flex_resolve::resolve::is_primitive_type_name(&name)
                    || catalog.has_definition(&name)
                {
                    unit.deps.add_kinded(
                        flex_ids::QName::parse_any(&name),
                        flex_ids::DepKinds::EXPRESSION,
                    );
                }
            }
        }
    }
}

//! `AscAdapter::analyze` body (split from `mod.rs` for the layout
//! cap and parallelism): the sequential implementation,
//! shared verbatim by the trait `analyze` and the `analyze_batch`
//! hook. Takes the symbol table read-only — the one change the
//! batch path needs; sequential `analyze` only ever read it too
//! (catalog construction, embed validation lookups, ABC member
//! tables, package-function probes all take `&SymbolTable`).

use super::AscAdapter;
use super::as3_phase;
use super::augmented_symbols;
use super::harvest_multi_names;
use super::lower_asc_program;
use super::run_as3_extensions;
use super::strip_trace;
use crate::adapters::fail;
use crate::adapters::parse_asc_with_expanded;
use ash_resolve::{CompilationUnit, CompileError, Source, Stage};

impl AscAdapter {
    /// Sequential analyze effects for one unit/pass against a
    /// read-only symbol snapshot (see module doc). Shared state
    /// audit: reads `self` configuration (immutable
    /// during a compile), the snapshot, and `self.abc` /
    /// `self.source_path` caches — both `Sync` with pure-function
    /// answers (`AbcCache` audit; `SourcePath` caches are
    /// `Arc<Mutex<…>>` and only memoize filesystem answers) — plus
    /// files on disk. Writes only `unit`. `augmented_symbols`
    /// clones the snapshot before stub-seeding its clone, so the
    /// shared table is never mutated here.
    #[expect(
        clippy::too_many_lines,
        reason = "one sequential analyze pass over a unit (parse, resolve, extend, record)"
    )]
    pub(super) fn analyze_with(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &ash_resolve::SymbolTable,
    ) -> Result<(), CompileError> {
        let stage = match pass {
            1 => Stage::Analyze1,
            2 => Stage::Analyze2,
            3 => Stage::Analyze3,
            _ => Stage::Analyze4,
        };
        // `[Embed]` transcoding validation first (`EmbedEvaluator` runs in
        // parse2, ahead of analysis): reference-fidelity errors abort here.
        let (rc, expanded, segments) =
            parse_asc_with_expanded(source, stage, &self.defines, self.memo())?;
        let mut stripped;
        let program: &ash_asc_parser::ast::Program = if self.omit_trace_statements && !self.debug {
            stripped = (*rc).clone();
            strip_trace::strip_trace_statements(&mut stripped);
            &stripped
        } else {
            &rc
        };
        if pass == 1 {
            let text = source
                .load_text()
                .map_err(|message| fail(source, stage, message))?;
            super::super::embed::validate_embeds(
                source,
                program,
                &text,
                symbols,
                self.source_path.as_ref(),
            )?;
        }
        // Real name resolution (`FlowAnalyzer` fa_part1 + `resolveInheritance`).
        let mut lowered = lower_asc_program(program);
        // Declarative per-use deps over the lowered skeleton (superclass /
        // interfaces / member types, `i`/`s` kinds) — the resolver's
        // expression-level names join the same list below.
        for dep in crate::dependencies::program_dependencies(&lowered) {
            unit.deps.add_kinded(
                ash_ids::QName::parse_any(&dep.qname),
                ash_ids::DepKinds::from_codes(dep.kind.code()),
            );
        }
        let mut resolver = ash_asc_semantics::semantics::Resolver::new();
        resolver.set_strict(self.strict);
        resolver.set_config_defines(&self.defines);
        resolver.set_generated_source(source.is_generated());
        let scoped = crate::asc_lower::host_scope_program(program);
        resolver.add_source(&source.name, &scoped);
        // Per-use refresh with the full table (SWC seeds + every unit's
        // definitions via `resolveInheritance`): staged siblings resolve here.
        let catalog = ash_resolve::resolve::SymbolCatalog::with_source_path(
            symbols,
            self.source_path.as_ref(),
        );
        for dep in resolver.referenced_definitions(Some(&catalog)) {
            if !ash_resolve::resolve::is_wildcard_spec(&dep.qname)
                && !self.is_package_function_dep(&dep, symbols)
            {
                unit.deps.add_kinded(
                    ash_ids::QName::parse_any(&dep.qname),
                    ash_ids::DepKinds::from_codes(dep.kind.code()),
                );
            }
        }
        // Unresolved MultiNames for the driver resolve phases, at the
        // Java transfer points: analyze1 namespaces (`As3Compiler.java:544`),
        // analyze2 types/namespaces/expressions (`:606-611`, imports `:611-616`).
        {
            use ash_asc_semantics::semantics::DepKind;
            match pass {
                1 => harvest_multi_names(&resolver, unit, &[DepKind::Namespace]),
                2 => {
                    harvest_multi_names(
                        &resolver,
                        unit,
                        &[DepKind::Signature, DepKind::Namespace, DepKind::Expression],
                    );
                    if self.strict {
                        let (packages, definitions) = resolver.import_statements();
                        for package in packages {
                            unit.resolve_state
                                .add_import_package(ash_ids::Symbol::intern(&package));
                        }
                        for definition in definitions {
                            unit.resolve_state
                                .add_import_definition(ash_ids::QName::parse_any(&definition));
                        }
                    }
                }
                _ => {}
            }
        }
        // The error check sees the same world as dependency collection:
        // SWC-seeded (and sibling) definitions resolve here, mirroring
        // `resolveImportStatements` running against the SWC context — plus
        // the member tables for SWC-defined bases, mirroring the
        // reference's ABC-backed inheritance checks.
        let tables = ash_resolve::resolve::AbcMemberTables::new(symbols.snapshot_arc(), &self.abc)
            .with_source_path(self.source_path.as_ref());
        // Thin-config compiles (no SWC seeds for the generated
        // factory's bare framework references) provision minimal
        // stub definitions for the resolution check only, mirroring
        // the hermetic test provisioning in
        // `tests/generated_units.rs`; full catalogs take the
        // unchanged path and dependency collection above is
        // unaffected.
        let augmented = augmented_symbols(symbols);
        let (stubbed, provable) = catalog_proofs(symbols);
        let resolution = match &augmented {
            Some(augmented) => {
                let catalog = ash_resolve::resolve::SymbolCatalog::with_source_path(
                    augmented,
                    self.source_path.as_ref(),
                );
                let tables =
                    ash_resolve::resolve::AbcMemberTables::new(augmented.snapshot_arc(), &self.abc)
                        .with_source_path(self.source_path.as_ref());
                resolver.finish_with_catalog(Some(&catalog), Some(&tables))
            }
            None => resolver.finish_with_catalog(Some(&catalog), Some(&tables)),
        };
        let errors = resolution_errors(
            &resolution,
            &segments,
            &expanded,
            stubbed,
            &provable,
            source,
        );
        if !errors.is_empty() {
            return Err(fail(source, stage, errors.join("; ")));
        }
        // Real extension passes over the lowered skeleton.
        if let Some(phase) = as3_phase(stage) {
            run_as3_extensions(phase, &mut lowered)
                .map_err(|message| fail(source, stage, message))?;
        }
        unit.context.set(
            format!("asc.analyze{pass}"),
            lowered.classes.len().to_string(),
        );
        Ok(())
    }
}

/// Catalog completeness proofs for one analyze pass: `(stubbed,
/// provable)` — stubbed = no `.swc`-sourced definitions at all (the
/// framework views are stub/source provisions that cannot prove
/// absence for `OverrideNotFound`); provable = per-family real-SWC
/// presence for `UnresolvedImport` (hermetic provisions fake the
/// `.swc` source marker; partial catalogs lack the globals).
fn catalog_proofs(symbols: &ash_resolve::SymbolTable) -> (bool, std::collections::HashSet<String>) {
    let stubbed = !symbols
        .definitions()
        .values()
        .any(|source| source.to_ascii_lowercase().ends_with(".swc"));
    let provable = super::super::gen_scripts::provable_families(symbols);
    (stubbed, provable)
}

/// Rendered resolution errors for one analyze pass. Stub-seeded
/// (thin) catalogs cannot prove absence, and generated units carry
/// the generator's own override markers against framework surfaces
/// the catalog may only stub (`mx_internal` traits, interface
/// aliases): both stay silent for `OverrideNotFound` (1020), like
/// the other catalog-completeness-dependent diagnostics. User-code
/// units with a complete catalog still report it.
/// `UnresolvedImport` stays silent unless the import's top-level
/// family has real SWC-sourced definitions (`provable`): stub
/// provisions seed only the framework views the hermetic corpus
/// exercises, so an absent external package proves nothing there
/// (real globals seeds do report it, e.g. an `airglobal.swc` lacking
/// the AIR packages a wildcard import names).
fn resolution_errors(
    resolution: &ash_asc_semantics::semantics::Resolution,
    segments: &[super::IncludeSegment],
    expanded: &str,
    stubbed: bool,
    provable: &std::collections::HashSet<String>,
    source: &Source,
) -> Vec<String> {
    resolution
        .errors()
        .filter(|diag| {
            let stub_suppressed =
                stubbed && diag.code == ash_asc_parser::diag::AscCode::OverrideNotFound;
            let import_suppressed = diag.code == ash_asc_parser::diag::AscCode::UnresolvedImport
                && super::super::gen_scripts::unresolved_import_package(&diag.message).is_some_and(
                    |pkg| {
                        super::super::gen_scripts::is_external_family(&pkg)
                            && !provable.contains(super::super::gen_scripts::path_family(&pkg))
                    },
                );
            let generated_suppressed = source.is_generated()
                && diag.code == ash_asc_parser::diag::AscCode::OverrideNotFound;
            !stub_suppressed && !import_suppressed && !generated_suppressed
        })
        .map(|diag| {
            let diag = remap_include_origin(diag, segments, expanded);
            format!("{}: {}", diag.path, diag.message_with_position())
        })
        .collect()
}

/// Diagnostics landing in spliced include text carry the included
/// file's coordinates (the reference parser parses the included
/// program under its own origin, `Parser.java:4882-4884`), not the
/// includer's expanded line/column. The rendered header file stays
/// the unit source (stage failures are unit-scoped in the port).
fn remap_include_origin(
    diag: &ash_asc_semantics::semantics::Diagnostic,
    segments: &[super::IncludeSegment],
    expanded: &str,
) -> ash_asc_semantics::semantics::Diagnostic {
    let mut diag = diag.clone();
    if let Some((_, line, column)) = super::include_origin(segments, expanded, diag.span.offset) {
        let trailer = format!(" [at {}:{}]", diag.span.line, diag.span.column);
        diag.message = diag
            .message
            .replace(&trailer, &format!(" [at {line}:{column}]"));
        diag.span.line = line;
        diag.span.column = column;
    }
    diag
}

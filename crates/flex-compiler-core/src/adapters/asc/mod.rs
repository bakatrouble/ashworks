//! `As3Compiler` adapter: real `asc-frontend` parse plus the eight extension passes.

mod class_file;
mod include;
mod options;
mod parse1;
pub(crate) mod strip_trace;
mod symbols;

pub(crate) use class_file::check_class_filename;
pub(crate) use include::{IncludeSegment, expand_includes_mapped};
pub(crate) use symbols::augmented_symbols;
use symbols::harvest_multi_names;
pub use symbols::seed_factory_stubs;

use super::asc_lower::{as3_phase, finish_generate_with, lower_asc_program, run_as3_extensions};
use super::{fail, parse_asc_with, parse_asc_with_expanded};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};
use strip_trace::strip_trace_statements;

/// `As3Compiler` + the eight extension passes (slot [`CompilerSlot::Asc`]).
///
/// `parse1` runs the real `asc-frontend` parser and registers top-level
/// QNames + import/base dependencies. `analyze` runs the real
/// `semantics::Resolver` plus the matching `flex-as3` extension phase over
/// [`lower_asc_program`] output. `generate` runs the Generate-phase passes
/// and emits real ABC bytes via [`crate::abc_emit`].
#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "strict/omit-trace/debug/optimize/keep-embed are independent compiler-configuration toggles, not a state machine"
)]
pub struct AscAdapter {
    /// `compiler.strict` (`-strict`, default true): undefined calls become
    /// `Call to a possibly undefined method …` errors.
    pub strict: bool,
    /// Mirror of `compiler.omit-trace-statements` (reference default on).
    pub omit_trace_statements: bool,
    /// Mirror of `compiler.debug` (reference mxmlc default off).
    pub debug: bool,
    /// Mirror of `compiler.optimize` (effective default on:
    /// `frameworks/flex-config.xml:117` sets `<optimize>true</optimize>`
    /// over the `CompilerConfiguration.java:1463` field default).
    /// Gates the go-to-definition `file=` item via `!optimize`
    /// (`As3Compiler.java:678-679`).
    pub optimize: bool,
    /// `-compiler.keep-as3-metadata` names `Embed`
    /// (`BytecodeEmitter`'s `keepEmbed` gate; reference default off).
    pub keep_embed_metadata: bool,
    /// `-compiler.keep-generated-actionscript`: forces AST generation
    /// off (`CompilerConfiguration.java:1067-1071`), so synthetic
    /// MXML-document units compile from generated text and their
    /// namespace-variable loads take the plain kind (see the
    /// `mxml_document` gate in `generate`).
    pub keep_generated_actionscript: bool,
    /// `-define=CONFIG::name,value` pairs: `CONFIG::name { … }` blocks
    /// splice only when truthy, undefined names error at parse.
    pub defines: Vec<(String, String)>,
    /// Player/framework ABC member tables (lazily parsed per defining
    /// SWC, cached per compile): inherited player members (`message`,
    /// `dispatchEvent`) resolve instead of erroring, while genuinely
    /// unknown names still error.
    abc: crate::resolve::AbcCache,
    /// Compiler source path; fused into per-use resolution catalogs
    /// (`SymbolCatalog::with_source_path`, mirroring `CompilerAPI.
    /// hasDefinition`/`hasPackage` over `SourcePath`) so same-package
    /// sibling `.as` files resolve without being SWC seeds
    /// (`CompilerAPI.java:3387-3410`; `SourcePath.java:146-214`).
    source_path: Option<crate::SourcePath>,
}

impl Default for AscAdapter {
    fn default() -> Self {
        AscAdapter {
            strict: true,
            omit_trace_statements: true,
            debug: false,
            optimize: true,
            keep_embed_metadata: false,
            keep_generated_actionscript: false,
            defines: Vec::new(),
            abc: crate::resolve::AbcCache::new(),
            source_path: None,
        }
    }
}

impl SubCompiler for AscAdapter {
    fn name(&self) -> &'static str {
        "asc"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::AS
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        parse_asc_with(source, Stage::Preprocess, &self.defines).map(|_| ())
    }

    fn preprocess_batch(
        &self,
        sources: &[&Source],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        use rayon::prelude::*;
        // Slice 3a (FLEX-1): `preprocess` is pure per source — it
        // takes no symbol table or unit, touches no cache, and
        // reads only `self.defines` (immutable during a compile)
        // plus the source/includes on disk; the parser is a fresh
        // per-call instance. Rayon `collect` keeps input order;
        // `jobs <= 1` / singletons stay serial (driver fallback).
        if jobs <= 1 || sources.len() <= 1 {
            return None;
        }
        let threads = jobs.min(sources.len());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?;
        Some(pool.install(|| {
            sources
                .par_iter()
                .map(|source| self.preprocess(source))
                .collect()
        }))
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.parse1_with(source, unit, symbols)
    }

    fn parse1_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        use rayon::prelude::*;
        // Slice 2 (FLEX-1): independent units parse concurrently
        // against the read-only snapshot; rayon `collect` keeps
        // results in input order. `jobs <= 1` / singletons stay on
        // the serial trait path (driver fallback), never a pool.
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .ok()?;
        Some(pool.install(|| {
            items
                .par_iter_mut()
                .map(|(source, unit)| self.parse1_with(source, unit, symbols))
                .collect()
        }))
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        // `parse2` in Java re-enters the ASC parser for the second half;
        // the spike re-parses to validate (trees are released between
        // phases in `batch2`, same as Java's early tree release).
        parse_asc_with(source, Stage::Parse2, &self.defines).map(|_| {
            unit.context.set("asc.parse2", "ok");
        })
    }

    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let stage = match pass {
            1 => Stage::Analyze1,
            2 => Stage::Analyze2,
            3 => Stage::Analyze3,
            _ => Stage::Analyze4,
        };
        // `[Embed]` transcoding validation first (`EmbedEvaluator` runs in
        // parse2, ahead of analysis): reference-fidelity errors abort here.
        let mut program = parse_asc_with(source, stage, &self.defines)?;
        strip_trace::strip_trace_if_omitted(&mut program, self.omit_trace_statements, self.debug);
        if pass == 1 {
            let text = source
                .load_text()
                .map_err(|message| fail(source, stage, message))?;
            super::embed::validate_embeds(source, &program, &text, symbols)?;
        }
        // Real name resolution (`FlowAnalyzer` fa_part1 + `resolveInheritance`).
        let mut lowered = lower_asc_program(&program);
        // Declarative per-use deps over the lowered skeleton (superclass /
        // interfaces / member types, `i`/`s` kinds) — the resolver's
        // expression-level names join the same list below.
        for dep in flex_as3::dependencies::program_dependencies(&lowered) {
            unit.add_dependency_kinded(dep.qname, dep.kind.code());
        }
        let mut resolver = asc_frontend::semantics::Resolver::new();
        resolver.set_strict(self.strict);
        resolver.add_source(&source.name, &program);
        // Per-use refresh with the full table (SWC seeds + every unit's
        // definitions via `resolveInheritance`): staged siblings resolve
        // here even though analysis stays per-unit.
        let catalog =
            crate::resolve::SymbolCatalog::with_source_path(symbols, self.source_path.as_ref());
        for dep in resolver.referenced_definitions(Some(&catalog)) {
            if !crate::resolve::is_wildcard_spec(&dep.qname)
                && !self.is_package_function_dep(&dep, symbols)
            {
                unit.add_dependency_kinded(dep.qname, dep.kind.code());
            }
        }
        // Unresolved MultiNames for the driver resolve phases, at the
        // Java transfer points: analyze1 namespaces
        // (`As3Compiler.java:544`), analyze2 types + namespaces +
        // runtime expressions (`:606-611`) and, under strict only, the
        // import statements (`:611-616`).
        {
            use asc_frontend::semantics::DepKind;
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
                            unit.resolve_state.add_import_package(package);
                        }
                        for definition in definitions {
                            unit.resolve_state.add_import_definition(definition);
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
        let tables = crate::resolve::AbcMemberTables::new(&*symbols, &self.abc);
        // Thin-config compiles (no SWC seeds for the generated
        // factory's bare framework references) provision minimal
        // stub definitions for the resolution check only, mirroring
        // the hermetic test provisioning in
        // `tests/generated_units.rs`; full catalogs take the
        // unchanged path and dependency collection above is
        // unaffected.
        let resolution = match augmented_symbols(symbols) {
            Some(augmented) => {
                let catalog = crate::resolve::SymbolCatalog::with_source_path(
                    &augmented,
                    self.source_path.as_ref(),
                );
                let tables = crate::resolve::AbcMemberTables::new(&augmented, &self.abc);
                resolver.finish_with_catalog(Some(&catalog), Some(&tables))
            }
            None => resolver.finish_with_catalog(Some(&catalog), Some(&tables)),
        };
        let errors: Vec<String> = resolution
            .errors()
            .map(|diag| format!("{}: {}", diag.path, diag.message_with_position()))
            .collect();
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

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        // Generate sees the same include-expanded text as every other phase
        // (included declarations must reach ABC, not just resolution), and
        // the same multi-error recovery: a direct `generate` call on a
        // broken unit reports every syntax diagnostic, exactly like
        // preprocess/parse1/analyze (`parse_asc_with`).
        let (mut program, text) = parse_asc_with_expanded(source, Stage::Generate, &self.defines)?;
        // `omitTrace` (`!debug && omit-trace-statements`, both reference
        // defaults): bare `trace(...)` calls become empty statements
        // (reference `NodeFactory.callExpression`).
        if self.omit_trace_statements && !self.debug {
            strip_trace_statements(&mut program);
        }
        // Diagnostic render of the pass-rewritten program; link input is the
        // real ABC emitted below.
        let code = flex_as3::ast::render(&lower_asc_program(&program));
        unit.record_frame_metadata(&text);
        unit.generated_text = Some(code);
        finish_generate_with(
            source,
            unit,
            &program,
            &text,
            crate::abc_emit::EmitOptions {
                strict: self.strict,
                debug: self.debug,
                // `MetaDataEvaluator(debug, !optimize)`
                // (`As3Compiler.java:678-679`).
                go_to_file: !self.optimize,
                keep_embed_metadata: self.keep_embed_metadata,
                // Synthetic MXML renderer units (driver-flagged
                // `mxml.extra_document`) are MxmlCompiler documents in
                // Java, so their namespace-variable loads take the
                // MXML-document kind; plain .as / PreLink units keep
                // the package kind. `-keep-generated-actionscript`
                // forces AST generation off
                // (`CompilerConfiguration.java:1067-1071`;
                // `ImplementationCompiler.java:200-225`), and renderer
                // documents then compile from generated text like
                // plain .as units.
                mxml_document: unit.context.get("mxml.extra_document").is_some()
                    && !self.keep_generated_actionscript,
                debug_line_map: None,
                source_eof_line: None,
                interface_first_dep: false,
                implements_entry_ordinal: unit.implements_entry_ordinal,
                debug_ops: None,
                debug_file_verbatim: false,
                debug_relative_path: None,
                file_private_ticket: None,
                // Renderer companions: Java document origin (see
                // `renderer_units::record`).
                emit_source_name: unit
                    .context
                    .get("mxml.extra_emit_source")
                    .map(str::to_string),
                embed_css_asset: false,
            },
        )
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.bytes.is_none() {
            return Err(fail(
                source,
                Stage::Postprocess,
                "no output bytes".to_string(),
            ));
        }
        Ok(())
    }
}

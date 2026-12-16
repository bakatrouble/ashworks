//! `As3Compiler` adapter: real `asc-frontend` parse plus the eight extension passes.

mod analyze;
mod class_file;
mod generate;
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

use super::asc_lower::{as3_phase, lower_asc_program, run_as3_extensions};
use super::{fail, parse_asc_with};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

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
    /// In-compile parse memo switch (slice 6; memo is an
    /// optimization only — off = today's fresh parse per site).
    pub parse_memo_enabled: bool,
    /// Shared parsed trees keyed by expanded-text + defines
    /// (slice 6). Adapter-lived; both CLIs build a fresh adapter
    /// per compile and keys are content hashes, so reuse across
    /// compiles can only hit identical trees.
    parse_memo: super::ParseMemo<asc_frontend::ast::Program>,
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
            parse_memo_enabled: true,
            parse_memo: super::ParseMemo::new(),
            abc: crate::resolve::AbcCache::new(),
            source_path: None,
        }
    }
}

impl AscAdapter {
    fn memo(&self) -> Option<&super::ParseMemo<asc_frontend::ast::Program>> {
        self.parse_memo_enabled.then_some(&self.parse_memo)
    }

    /// `(hits, misses)` of the in-compile parse memo (slice 6).
    #[must_use]
    pub fn parse_memo_stats(&self) -> (u64, u64) {
        self.parse_memo.stats()
    }
}

impl SubCompiler for AscAdapter {
    fn name(&self) -> &'static str {
        "asc"
    }

    // `parse1_with` takes the symbol table read-only (definitions
    // register via the driver's resolveInheritance from the unit);
    // its catalog-dependent dep edges re-derive live at analyze.
    fn parse_caching_eligible(&self) -> bool {
        true
    }

    // `analyze_with` takes the symbol table read-only (audit in
    // `analyze.rs`); all four passes write only the unit.
    fn analyze_caching_eligible(&self) -> bool {
        true
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::AS
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        parse_asc_with(source, Stage::Preprocess, &self.defines, self.memo()).map(|_| ())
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
        parse_asc_with(source, Stage::Parse2, &self.defines, self.memo()).map(|_| {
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
        // Slice 10: record source-path probes per pass (the
        // catalog resolves bare/wildcard references through
        // `find_file`); records accumulate for the analyze delta.
        let session = crate::resolve::ProbeSession::start();
        let result = self.analyze_with(source, pass, unit, symbols);
        let probes = session.finish();
        if result.is_ok() {
            unit.parse_probes.extend(probes);
        }
        result
    }

    fn parse2_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        use rayon::prelude::*;
        // Slice 4 (FLEX-1): `parse2` is pure per unit — fresh
        // parser over `self.defines`, writes only the unit's
        // context marker, takes no symbol table.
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
                .map(|(source, unit)| self.parse2(source, unit))
                .collect()
        }))
    }

    fn analyze_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        pass: u8,
        symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        use rayon::prelude::*;
        // Slice 4 (FLEX-1): independent units analyze concurrently
        // against the read-only snapshot (purity audit in
        // `analyze.rs`); rayon `collect` keeps input order.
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
                .map(|(source, unit)| self.analyze_with(source, pass, unit, symbols))
                .collect()
        }))
    }

    fn postprocess_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        use rayon::prelude::*;
        // Slice 4 (FLEX-1): `postprocess` only checks the unit's
        // own bytes — pure per unit.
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
                .map(|(source, unit)| self.postprocess(source, unit))
                .collect()
        }))
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.generate_with(source, unit)
    }

    fn supports_generate_batch(&self) -> bool {
        // Slice 5 (FLEX-1): Asc generate ignores the symbol table
        // and reads only filled unit fields (see `generate.rs`
        // audit); the driver replays fills serially before the
        // hook and admits only embed/include/trace-free,
        // ticket-inert, cache-free sweeps.
        true
    }

    fn generate_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        use rayon::prelude::*;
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
                .map(|(source, unit)| self.generate_with(source, unit))
                .collect()
        }))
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

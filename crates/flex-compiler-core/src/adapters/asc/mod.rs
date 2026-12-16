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
pub use include::included_file_paths;
pub(crate) use include::{
    IncludeSegment, cycle_diagnostics, expand_includes_mapped, include_origin,
};
pub(crate) use symbols::augmented_symbols;
use symbols::harvest_multi_names;
pub use symbols::seed_factory_stubs;

use super::asc_lower::{as3_phase, lower_asc_program, run_as3_extensions};
use super::{fail, parse_asc_with};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

mod constructors;
pub use constructors::AscAdapter;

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
        let pool = crate::adapters::pool::cached_pool(threads)?;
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
        let pool = crate::adapters::pool::cached_pool(threads)?;
        Some(pool.install(|| {
            items
                .par_iter_mut()
                .map(|(source, unit)| self.parse1_with(source, unit, symbols))
                .collect()
        }))
    }

    // Slice 12 rung (a): split prepare/tail, Asc admitted.
    fn supports_parse1_two_phase(&self) -> bool {
        true
    }
    fn parse1_prepare_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<crate::api::Parse1Prepared>> {
        crate::api::rayon_batch_mut(items, jobs, |item| {
            self.parse1_prepare_with(item.0, item.1)
                .map(|program| Some(Box::new(program) as Box<dyn std::any::Any + Send>))
        })
    }
    fn parse1_tail(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
        payload: Option<Box<dyn std::any::Any + Send>>,
    ) -> Result<(), CompileError> {
        let Some(payload) = payload else {
            return Err(fail(
                source,
                Stage::Parse1,
                "missing prepared program".to_string(),
            ));
        };
        let program = payload
            .downcast::<asc_frontend::ast::Program>()
            .map_err(|_| {
                fail(
                    source,
                    Stage::Parse1,
                    "invalid prepared program".to_string(),
                )
            })?;
        self.parse1_tail_with(source, unit, symbols, &program);
        Ok(())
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
        let pool = crate::adapters::pool::cached_pool(threads)?;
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
        let pool = crate::adapters::pool::cached_pool(threads)?;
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
        let pool = crate::adapters::pool::cached_pool(threads)?;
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
        // Slice 6 (FLEX-1): Asc generate reads only the unit
        // snapshot in its record half (`generate.rs` audit) and
        // filled fields in its emit half; the driver replays
        // fills/tickets/cache gate/record application serially
        // between the halves.
        true
    }

    fn generate_prepare_batch(
        &self,
        items: &[(&Source, &CompilationUnit)],
        _symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<crate::adapters::asc_lower::PreparedGenerate, CompileError>>> {
        use rayon::prelude::*;
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = crate::adapters::pool::cached_pool(threads)?;
        Some(pool.install(|| {
            items
                .par_iter()
                .map(|(source, unit)| self.prepare_generate(source, unit))
                .collect()
        }))
    }

    fn generate_emit_batch(
        &self,
        items: &mut [(&Source, &mut CompilationUnit)],
        prepared: &mut [Option<crate::adapters::asc_lower::PreparedGenerate>],
        _symbols: &crate::SymbolTable,
        jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        use rayon::prelude::*;
        if jobs <= 1 || items.len() <= 1 {
            return None;
        }
        let threads = jobs.min(items.len());
        let pool = crate::adapters::pool::cached_pool(threads)?;
        Some(pool.install(|| {
            items
                .par_iter_mut()
                .zip(prepared.par_iter_mut())
                .map(|((source, unit), prepared)| match prepared.as_ref() {
                    Some(prepared) => self.emit_prepared_unit(source, unit, prepared),
                    None => Err(crate::adapters::fail(
                        source,
                        Stage::Generate,
                        "missing prepared generate".to_string(),
                    )),
                })
                .collect()
        }))
    }

    fn generate_emit(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        prepared: crate::adapters::asc_lower::PreparedGenerate,
        _symbols: &crate::SymbolTable,
    ) -> Result<(), CompileError> {
        self.emit_prepared_unit(source, unit, &prepared)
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

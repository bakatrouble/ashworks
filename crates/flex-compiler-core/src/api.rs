//! Driver contracts: slots, stages, and the sub-compiler / pre-link / benchmark seams.

use crate::{CompilationUnit, CompileConfig, CompileError, Source, SymbolTable};
/// MIME types dispatched by `WebTierAPI.getCompilers`, in array order.
/// First `is_supported` match wins in [`Driver::compiler_for`], mirroring
/// `CompilerAPI.getCompiler`.
pub mod mime {
    pub const AS: &str = "text/as";
    pub const MXML: &str = "text/mxml";
    pub const ABC: &str = "application/x-actionscript-bytecode";
    pub const FXG: &str = "text/fxg";
    pub const PROPERTIES: &str = "text/properties";
    pub const CSS: &str = "text/css";
}

/// Canonical sub-compiler slot order from `WebTierAPI.getCompilers`:
/// `{ asc, mxmlc, abc, fxg, prop(i18n), css }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompilerSlot {
    Asc,
    Mxml,
    Abc,
    Fxg,
    I18n,
    Css,
}

impl CompilerSlot {
    /// All slots in canonical dispatch order.
    pub const ORDER: [CompilerSlot; 6] = [
        CompilerSlot::Asc,
        CompilerSlot::Mxml,
        CompilerSlot::Abc,
        CompilerSlot::Fxg,
        CompilerSlot::I18n,
        CompilerSlot::Css,
    ];

    /// Default MIME type served by this slot (informational; the real
    /// decision lives in each sub-compiler's `is_supported`).
    #[must_use]
    pub fn mime(&self) -> &'static str {
        match self {
            CompilerSlot::Asc => mime::AS,
            CompilerSlot::Mxml => mime::MXML,
            CompilerSlot::Abc => mime::ABC,
            CompilerSlot::Fxg => mime::FXG,
            CompilerSlot::I18n => mime::PROPERTIES,
            CompilerSlot::Css => mime::CSS,
        }
    }
}

/// Pipeline stages. Mirrors the `SubCompiler` phase contract
/// (`preprocess`, `parse1/2`, `analyze1..4`, `generate`, `postprocess`)
/// plus the driver-side resolve steps interleaved by `batch1`/`batch2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    Preprocess,
    Parse1,
    ResolveInheritance,
    Parse2,
    Analyze1,
    ResolveNamespace,
    Analyze2,
    ResolveType,
    Analyze3,
    Analyze4,
    Generate,
    Postprocess,
    ResolveExpression,
}
pub(crate) fn rayon_batch<T, U, F>(items: &[T], jobs: usize, f: F) -> Option<Vec<U>>
where
    T: Sync,
    F: Fn(&T) -> U + Send + Sync,
    U: Send,
{
    use rayon::prelude::*;
    if jobs <= 1 || items.len() <= 1 {
        return None;
    }
    let pool = crate::adapters::pool::cached_pool(jobs.min(items.len()))?;
    Some(pool.install(|| items.par_iter().map(f).collect()))
}

pub(crate) fn rayon_batch_mut<T, U, F>(items: &mut [T], jobs: usize, f: F) -> Option<Vec<U>>
where
    T: Send,
    F: Fn(&mut T) -> U + Send + Sync,
    U: Send,
{
    use rayon::prelude::*;
    if jobs <= 1 || items.len() <= 1 {
        return None;
    }
    let pool = crate::adapters::pool::cached_pool(jobs.min(items.len()))?;
    Some(pool.install(|| items.par_iter_mut().map(f).collect()))
}

pub(crate) fn rayon_batch_zip_mut<T, U, V, F>(
    a: &mut [T],
    b: &mut [U],
    jobs: usize,
    f: F,
) -> Option<Vec<V>>
where
    T: Send,
    U: Send,
    F: Fn(&mut T, &mut U) -> V + Send + Sync,
    V: Send,
{
    use rayon::prelude::*;
    if jobs <= 1 || a.len() <= 1 {
        return None;
    }
    let pool = crate::adapters::pool::cached_pool(jobs.min(a.len()))?;
    Some(pool.install(|| {
        a.par_iter_mut()
            .zip(b.par_iter_mut())
            .map(|(x, y)| f(x, y))
            .collect()
    }))
}

/// One prepared phase-A parse1 result (slice 12): tail payload.
pub(crate) type Parse1Prepared = Result<Option<Box<dyn std::any::Any + Send>>, CompileError>;

/// Sub-compiler phase contract. Mirrors `flex2.compiler.SubCompiler`
/// (`preprocess`, `parse1/2`, `analyze1..4`, `generate`, `postprocess`).
pub trait SubCompiler {
    fn name(&self) -> &str;
    fn slot(&self) -> CompilerSlot;
    fn is_supported(&self, mime: &str) -> bool;
    fn preprocess(&self, source: &Source) -> Result<(), CompileError>;
    /// Batch `preprocess` hook (FLEX-1 slice 3a).
    fn preprocess_batch(
        &self,
        _sources: &[&Source],
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError>;
    /// Batch `parse1` hook (FLEX-1 slice 2).
    fn parse1_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Batch2 two-phase `parse1` admission (FLEX-1 slice 11).
    fn supports_parse1_two_phase(&self) -> bool {
        false
    }
    /// Phase-A catalog-free parse. Must not read `symbols`;
    /// `None` must not have mutated any unit (serial fallback).
    fn parse1_prepare_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Parse1Prepared>> {
        None
    }
    /// Phase-B catalog tail vs the live table before
    /// registration; consumes the payload. Default: none.
    fn parse1_tail(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
        _payload: Option<Box<dyn std::any::Any + Send>>,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError>;
    /// Parse-delta cache eligibility (FLEX-4 slice 4): skip
    /// `parse1`/`parse2` on a verified hit and replay the delta.
    /// Sound only when `parse1` writes solely to the unit (plus
    /// opt-in seeding capture) as a function of the parse key.
    /// Default `false`; `parse2` validation + context-only.
    fn parse_caching_eligible(&self) -> bool {
        false
    }
    /// Whether `parse1` registers definitions directly (MXML
    /// seeding, FLEX-4 slice 8): additions are delta-recorded
    /// and replayed define-if-absent. Needs the parse key to
    /// frame every consulted input. Default `false`.
    fn parse1_seeds_symbols(&self) -> bool {
        false
    }
    /// Analyze-delta eligibility (FLEX-4 slice 5): skip all
    /// passes on a verified hit; sound only when passes write
    /// solely to the unit as a function of the analyze key.
    /// No-op adapters stay out. Default `false`.
    fn analyze_caching_eligible(&self) -> bool {
        false
    }
    /// Batch `parse2` hook (FLEX-1 slice 4).
    fn parse2_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError>;
    /// Batch `analyze` hook (FLEX-1 slice 4).
    fn analyze_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _pass: u8,
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Batch `postprocess` hook (FLEX-1 slice 4).
    fn postprocess_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Whether this compiler supports the split `generate` hooks.
    fn supports_generate_batch(&self) -> bool {
        false
    }
    /// Record half for one unit: deltas from a read-only snapshot,
    /// mutating nothing. Default: unsupported.
    fn generate_prepare_one(
        &self,
        source: &Source,
        _unit: &CompilationUnit,
        _symbols: &SymbolTable,
    ) -> Result<crate::adapters::asc_lower::PreparedGenerate, CompileError> {
        Err(CompileError::SubCompilerFailed {
            stage: Stage::Generate,
            source: source.name.clone(),
            message: "generate_prepare unsupported".to_string(),
            kind: crate::SubCompilerFailureKind::Other,
        })
    }
    /// Record half of batch `generate` (FLEX-1 slice 6).
    fn generate_prepare_batch(
        &self,
        _items: &[(&Source, &CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<crate::adapters::asc_lower::PreparedGenerate, CompileError>>> {
        None
    }
    /// Emit half for one prepared unit. Default: unsupported.
    fn generate_emit_one(
        &self,
        source: &Source,
        _unit: &mut CompilationUnit,
        _prepared: &crate::adapters::asc_lower::PreparedGenerate,
        _symbols: &SymbolTable,
    ) -> Result<(), CompileError> {
        Err(CompileError::SubCompilerFailed {
            stage: Stage::Generate,
            source: source.name.clone(),
            message: "generate_emit unsupported".to_string(),
            kind: crate::SubCompilerFailureKind::Other,
        })
    }
    /// Emit half of batch `generate` (FLEX-1 slice 6).
    fn generate_emit_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _prepared: &mut [Option<crate::adapters::asc_lower::PreparedGenerate>],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Serial emit half (driver fallback). Default: unsupported.
    fn generate_emit(
        &self,
        source: &Source,
        _unit: &mut CompilationUnit,
        _prepared: crate::adapters::asc_lower::PreparedGenerate,
        _symbols: &SymbolTable,
    ) -> Result<(), CompileError> {
        Err(CompileError::SubCompilerFailed {
            stage: Stage::Generate,
            source: source.name.clone(),
            message: "generate_emit unsupported".to_string(),
            kind: crate::SubCompilerFailureKind::Other,
        })
    }
    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut SymbolTable,
    ) -> Result<(), CompileError>;
    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError>;
}

/// Pre-link hook (mirrors `flex2.compiler.PreLink`).
pub trait PreLink {
    /// Returns `true` if more sources were injected (run again).
    fn run(&mut self, sources: &mut Vec<Source>, units: &mut Vec<CompilationUnit>) -> bool;
    fn post_run(&mut self, units: &mut Vec<CompilationUnit>);
    /// Records the driver input source names (the initial `sources`
    /// of `CompilerAPI.compile`, `flex2/compiler/CompilerAPI.java:1483-1508`)
    /// before the first batch; default no-op.
    fn set_initial_sources(&mut self, _sources: &[String]) {}
    /// Records current `(source name, size)` pairs before each batch,
    /// so ticket simulation can charge `Source.size() / factor`
    /// (`CompilerAPI.java:1050-1062`, `Source.java:380-383`) instead
    /// of a stand-in size; default no-op.
    fn set_source_sizes(&mut self, _sizes: &[(String, u32)]) {}
    /// Records the driver symbol table's definition names (keyed by
    /// its mutation `version`), widening the ticket simulation's
    /// resolver universe to the driver's for `check*` gates
    /// (`CompilerAPI.java:1136,1183,1233`); default no-op.
    fn set_ticket_known_defs(&mut self, _version: u64, _defs: Vec<String>) {}
    /// Assign the file-private namespace ticket before `generate`.
    fn assign_file_private_tickets(
        &mut self,
        _units: &mut [CompilationUnit],
        _idx: usize,
        _factor: u32,
    ) {
    }
    /// Whether ticket assignment can change a unit's ticket.
    fn assigns_file_private_tickets(&self) -> bool {
        true
    }
}

/// No-op pre-link used when no `PreLink` is configured.
pub struct NoPreLink;

impl PreLink for NoPreLink {
    fn run(&mut self, _sources: &mut Vec<Source>, _units: &mut Vec<CompilationUnit>) -> bool {
        false
    }
    fn post_run(&mut self, _units: &mut Vec<CompilationUnit>) {}
    fn assigns_file_private_tickets(&self) -> bool {
        false
    }
}

/// Compile inputs handed to a pre-compile extension.
pub struct PreCompileInputs<'a> {
    pub sources: &'a mut Vec<Source>,
    pub symbols: &'a mut SymbolTable,
    pub config: &'a CompileConfig,
    pub compilers: &'a [&'a dyn SubCompiler],
    pub pre_link: &'a mut dyn PreLink,
}

/// Pre-compile extension hook (Java: JAR-manifest discovery).
pub trait PreCompileExtension {
    fn run(&self, inputs: &mut PreCompileInputs<'_>);
}

/// Timing hook. Mirrors `flex2.compiler.util.Benchmark`
/// (`benchmark`/`benchmark2` gated by `benchmarkCompilerDetails`).
pub trait Benchmark {
    fn mark(&mut self, label: &str);
}

/// Discards all marks (benchmark disabled, the default).
pub struct NullBenchmark;

impl Benchmark for NullBenchmark {
    fn mark(&mut self, _label: &str) {}
}

/// Records marks in order — used by tests and `--benchmark` wiring.
#[derive(Debug, Default)]
pub struct RecordingBenchmark {
    pub marks: Vec<String>,
}

impl Benchmark for RecordingBenchmark {
    fn mark(&mut self, label: &str) {
        self.marks.push(label.to_string());
    }
}

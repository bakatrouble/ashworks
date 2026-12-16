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
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs.min(items.len()))
        .build()
        .ok()?;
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
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs.min(items.len()))
        .build()
        .ok()?;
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
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs.min(a.len()))
        .build()
        .ok()?;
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
    /// Batch `preprocess` hook (parallelization slice 3a, FLEX-1):
    /// validate independent sources concurrently. `sources` are in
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
    /// Batch `parse1` hook (parallelization slice 2, FLEX-1): parse
    /// independent units concurrently against a read-only symbol
    fn parse1_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Batch2 two-phase `parse1` admission (slice 11): phase A
    /// reads no symbols, so the driver may parallelize it.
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
    /// Batch `parse2` hook (parallelization slice 4, FLEX-1): same
    /// contract as [`parse1_batch`], minus the symbol snapshot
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
    /// Batch `analyze` hook (parallelization slice 4, FLEX-1):
    /// analyze one pass over independent units concurrently against
    fn analyze_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _pass: u8,
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Batch `postprocess` hook (parallelization slice 4, FLEX-1):
    /// same contract as [`parse2_batch`]. `None` (the default)
    /// means unsupported: serial.
    fn postprocess_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Whether this compiler supports the slice-6 split
    /// `generate` hooks below. The driver admits parallel
    fn supports_generate_batch(&self) -> bool {
        false
    }
    /// Record half for one unit (slice 6/8): record deltas +
    /// prepared tree from a read-only snapshot, mutating
    /// nothing. Default: unsupported.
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
    /// Record half of batch `generate` (slice 6, FLEX-1):
    /// default maps `generate_prepare_one` over a rayon pool
    /// via `rayon_batch` in concrete impls (the trait default
    /// cannot rayon over `&Self` for non-`Sync` doubles).
    fn generate_prepare_batch(
        &self,
        _items: &[(&Source, &CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<crate::adapters::asc_lower::PreparedGenerate, CompileError>>> {
        None
    }
    /// Emit half for one prepared unit (slice 6/8). Default:
    /// unsupported.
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
    /// Emit half of batch `generate` (slice 6, FLEX-1). Default
    /// `None`; concrete impls map `generate_emit_one` via
    /// `rayon_batch_zip_mut`.
    fn generate_emit_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _prepared: &mut [Option<crate::adapters::asc_lower::PreparedGenerate>],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Serial emit half for one prepared unit (driver fallback
    /// when the emit pool cannot start). Default: unsupported.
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

/// Pre-link hook. Mirrors `flex2.compiler.PreLink` (`run` returns `true`
/// when new sources were added and pre-link must run again; `post_run`
pub trait PreLink {
    /// Returns `true` if more sources were injected (run again).
    fn run(&mut self, sources: &mut Vec<Source>, units: &mut Vec<CompilationUnit>) -> bool;
    fn post_run(&mut self, units: &mut Vec<CompilationUnit>);
    /// Records the driver input source names (the initial `sources`
    /// of `CompilerAPI.compile`, `flex2/compiler/CompilerAPI.java:1483-1508`)
    /// before the first batch; default no-op.
    fn set_initial_sources(&mut self, _sources: &[String]) {}
    /// Assign the exact file-private namespace ticket for
    /// `units[idx]` before its `generate` stage (the reference mints
    fn assign_file_private_tickets(
        &mut self,
        _units: &mut [CompilationUnit],
        _idx: usize,
        _factor: u32,
    ) {
    }
    /// Whether `assign_file_private_tickets` can change a unit's
    /// ticket (slice 5 admission for parallel `generate`: ticket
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

/// Compile inputs handed to a pre-compile extension. The fields are the
/// Rust equivalents of the argument list of `IPreCompileExtension.run`
pub struct PreCompileInputs<'a> {
    pub sources: &'a mut Vec<Source>,
    pub symbols: &'a mut SymbolTable,
    pub config: &'a CompileConfig,
    pub compilers: &'a [&'a dyn SubCompiler],
    pub pre_link: &'a mut dyn PreLink,
}

/// Pre-compile extension hook. Java discovers these from the JAR manifest
/// via `ExtensionManager.getPreCompileExtensions(...)` and runs every one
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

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
/// Media types (jpeg/png/svg/mp3/swf/xml/ttf/pbj/skin) go through
/// `Transcoder[]`, not `SubCompiler[]`.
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
/// Sub-compiler phase contract. Mirrors `flex2.compiler.SubCompiler`
/// (`preprocess`, `parse1/2`, `analyze1..4`, `generate`, `postprocess`).
/// Every phase takes the originating [`Source`] alongside the
/// [`CompilationUnit`] (Java phases reach it via `unit.getSource()`); the
/// driver owns both and passes them together.
/// Real impls live in [`crate::adapters`] (`AscAdapter`, `MxmlAdapter`,
/// `CssAdapter`, `SwcAdapter`); `flex-media` (FXG/transcoders), `abc`, i18n
/// plug in the same way.
pub trait SubCompiler {
    fn name(&self) -> &str;
    fn slot(&self) -> CompilerSlot;
    fn is_supported(&self, mime: &str) -> bool;
    fn preprocess(&self, source: &Source) -> Result<(), CompileError>;
    /// Batch `preprocess` hook (parallelization slice 3a, FLEX-1):
    /// validate independent sources concurrently. `sources` are in
    /// driver order; the result vector aligns with them.
    /// Implementations must produce exactly the per-source effects
    /// of sequential [`preprocess`] calls (errors included) — the
    /// driver applies workflow bits, benchmark marks, and
    /// first-error handling in input order over the returned
    /// results. `None` (the default) means unsupported: serial.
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
    /// snapshot. `items` are `(source, unit)` pairs in driver order;
    /// the result vector aligns with `items`. Implementations must
    /// produce exactly the per-unit effects of sequential [`parse1`]
    /// calls (same order/content, errors included) — the driver
    /// applies workflow bits, benchmark marks, and first-error
    /// handling in input order over the returned results. `None`
    /// (the default) means unsupported: the driver stays serial.
    fn parse1_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError>;
    /// Parse-delta cache eligibility (incremental slice 4): the
    /// driver may skip `parse1`/`parse2` on a verified parsed-entry
    /// hit and replay the captured post-`parse1` unit delta
    /// instead. Only sound when the adapter's `parse1` writes
    /// solely to the unit (never to the symbol table beyond what
    /// `resolveInheritance` re-registers from `unit.definitions`,
    /// or the opt-in seeding capture below) and its delta is a
    /// function of the parse key (content, options fingerprint,
    /// entry symbols, probe path). Default `false`. `parse2` must
    /// be validation + context-only.
    fn parse_caching_eligible(&self) -> bool {
        false
    }
    /// Whether `parse1` registers definitions directly into the
    /// symbol table (MXML source-path seeding, slice 8): the
    /// driver then snapshots the census at `parse1` entry,
    /// records the added definitions into the parsed delta, and
    /// replays them (define-if-absent, mirroring the seeding
    /// itself) on a restore. Only meaningful together with
    /// [`parse_caching_eligible`]; the parse key must frame every
    /// input the seeding consults. Default `false`.
    fn parse1_seeds_symbols(&self) -> bool {
        false
    }
    /// Analyze-delta cache eligibility (incremental slice 5):
    /// the driver may skip all analyze passes on a verified
    /// analyzed-entry hit and replay the post-`analyze4` unit
    /// delta captured before generate-time fills, with driver
    /// resolve phases replaying live between passes. Only sound
    /// when every analyze pass writes solely to the unit (never
    /// the symbol table) and its delta is a function of the
    /// analyze key (content, options fingerprint, entry symbols
    /// at analyze1). No-op analyze adapters gain nothing and
    /// stay out. Default `false`.
    fn analyze_caching_eligible(&self) -> bool {
        false
    }
    /// Batch `parse2` hook (parallelization slice 4, FLEX-1): same
    /// contract as [`parse1_batch`], minus the symbol snapshot
    /// (`parse2` takes no symbol table). `None` (the default) means
    /// unsupported: serial.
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
    /// a read-only symbol snapshot. `items` are `(source, unit)`
    /// pairs in driver order; the result vector aligns with
    /// `items`, and implementations must produce exactly the
    /// per-unit effects of sequential [`analyze`] calls for `pass`
    /// (same order/content, errors included) — the driver applies
    /// workflow bits, benchmark marks, and first-error handling in
    /// input order over the returned results, and its resolve
    /// phases (`resolveNamespace`/`resolveType`/`resolveExpression`)
    /// still run serially between barriers. `None` (the default)
    /// means unsupported: serial.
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
    /// Whether this compiler supports the `generate_batch` hook
    /// (slice 5, FLEX-1). The driver only replays its serial
    /// generate-time fills and calls the hook for compilers
    /// answering `true` under its admission checks (see
    /// `driver::generate_parallel`); the default `false` keeps
    /// every other compiler on the exact serial path.
    fn supports_generate_batch(&self) -> bool {
        false
    }
    /// Batch `generate` hook (slice 5, FLEX-1): emit independent
    /// units concurrently. The driver has already applied the
    /// serial fills (placeholders, external classes, implements
    /// ordinals, first-interface mark, ticket assignment) in
    /// source order before calling; implementations must produce
    /// exactly the per-unit effects of sequential [`generate`]
    /// calls *given those filled units*, against the read-only
    /// symbol snapshot. `None` (the default) means unsupported.
    fn generate_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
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
/// emits synthetic link-in units once stable). Real impl:
/// `flex2.tools.PreLink` (mix-ins, RSL/FRM wiring, style deps).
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
    /// it at the unit's `analyze1` execution; the port assigns at
    /// generate, where emission reads it). Default no-op: hermetic
    /// compiles without a catalog keep the emitter's default naming.
    fn assign_file_private_tickets(
        &mut self,
        _units: &mut [CompilationUnit],
        _idx: usize,
        _factor: u32,
    ) {
    }
    /// Whether `assign_file_private_tickets` can change a unit's
    /// ticket (slice 5 admission for parallel `generate`: ticket
    /// assignment simulates over a dependency snapshot that grows
    /// during the serial generate sweep, so a ticket-assigning
    /// pre-link keeps the whole sweep serial). Default `true` —
    /// conservative for implementations the driver cannot see
    /// through; `NoPreLink` and a catalog-less `DependencyPreLink`
    /// answer `false`.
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
/// (`flex2/compiler/CompilerAPI.java:1433-1436`,
/// `flex2/compiler/extensions/IPreCompileExtension.java:39-43`): the
/// source list extensions may grow, the symbol table, configuration,
/// sub-compilers, and the pre-link hook. Inputs the port does not model
/// (file spec, source path, resource containers, SWC context, license
/// map) have no counterpart here.
pub struct PreCompileInputs<'a> {
    pub sources: &'a mut Vec<Source>,
    pub symbols: &'a mut SymbolTable,
    pub config: &'a CompileConfig,
    pub compilers: &'a [&'a dyn SubCompiler],
    pub pre_link: &'a mut dyn PreLink,
}

/// Pre-compile extension hook. Java discovers these from the JAR manifest
/// via `ExtensionManager.getPreCompileExtensions(...)` and runs every one
/// at the top of `CompilerAPI.compile` before the first batch
/// (`CompilerAPI.java:1431-1437`); here they are registered explicitly on
/// the driver. `&self` mirrors a Java object reference — extensions mutate
/// the inputs, not themselves.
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

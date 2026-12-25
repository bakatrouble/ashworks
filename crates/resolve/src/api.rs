//! Compiler slot/stage enums: the dispatch vocabulary shared by
//! the driver, the prelink/resolve layers, and the language
//! adapters. (Extracted from `flex-compiler-core`'s `api` module
//! in the split; the driver re-exports both names.)

use crate::config::subcompiler_failure_record;
use crate::mime;
use crate::{CompilationUnit, CompileConfig, CompileError, Source, SymbolTable};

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

/// One prepared phase-A parse1 result (slice 12): tail payload.
pub type Parse1Prepared = Result<Option<Box<dyn std::any::Any + Send>>, CompileError>;

/// Sub-compiler phase contract. Mirrors `flex2.compiler.SubCompiler`
/// (`preprocess`, `parse1/2`, `analyze1..4`, `generate`, `postprocess`).
pub trait SubCompiler: Send + Sync {
    fn name(&self) -> &str;
    fn slot(&self) -> CompilerSlot;
    fn is_supported(&self, mime: &str) -> bool;
    fn preprocess(&self, source: &Source) -> Result<(), CompileError>;
    /// Batch `preprocess` hook.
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
    /// Batch `parse1` hook.
    fn parse1_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Batch2 two-phase `parse1` admission.
    fn supports_parse1_two_phase(&self) -> bool {
        false
    }
    /// Phase-A catalog-free parse. Must not read `symbols`;
    /// `None` must not have mutated any unit (driver pool fallback; no mutation).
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
    fn parse1_before_registration(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
        _payload: Option<Box<dyn std::any::Any + Send>>,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError>;
    /// Parse-delta cache eligibility: skip `parse1`/`parse2`
    /// on a verified hit and replay the delta. Default `false`.
    fn parse_caching_eligible(&self) -> bool {
        false
    }
    /// Whether `parse1` registers definitions directly (MXML
    /// seeding): additions are delta-recorded. Default `false`.
    fn parse1_seeds_symbols(&self) -> bool {
        false
    }
    /// Analyze-delta eligibility: skip all
    /// passes on a verified hit; sound only when passes write
    /// solely to the unit as a function of the analyze key.
    /// No-op adapters stay out. Default `false`.
    fn analyze_caching_eligible(&self) -> bool {
        false
    }
    /// Batch `parse2` hook.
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
    /// Batch `analyze` hook.
    fn analyze_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _pass: u8,
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<(), CompileError>>> {
        None
    }
    /// Batch `postprocess` hook.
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
    ) -> Result<crate::prepared::PreparedGenerate, CompileError> {
        let message = "generate_prepare unsupported".to_string();
        Err(CompileError::SubCompilerFailed {
            stage: Stage::Generate,
            source: source.name.clone(),
            records: vec![subcompiler_failure_record(
                Stage::Generate,
                &source.name,
                &message,
            )],
            message,
            kind: crate::SubCompilerFailureKind::Other,
        })
    }
    /// Record half of batch `generate`.
    fn generate_prepare_batch(
        &self,
        _items: &[(&Source, &CompilationUnit)],
        _symbols: &SymbolTable,
        _jobs: usize,
    ) -> Option<Vec<Result<crate::prepared::PreparedGenerate, CompileError>>> {
        None
    }
    /// Emit half for one prepared unit. Default: unsupported.
    fn generate_emit_one(
        &self,
        source: &Source,
        _unit: &mut CompilationUnit,
        _prepared: &crate::prepared::PreparedGenerate,
        _symbols: &SymbolTable,
    ) -> Result<(), CompileError> {
        let message = "generate_emit unsupported".to_string();
        Err(CompileError::SubCompilerFailed {
            stage: Stage::Generate,
            source: source.name.clone(),
            records: vec![subcompiler_failure_record(
                Stage::Generate,
                &source.name,
                &message,
            )],
            message,
            kind: crate::SubCompilerFailureKind::Other,
        })
    }
    /// Emit half of batch `generate`.
    fn generate_emit_batch(
        &self,
        _items: &mut [(&Source, &mut CompilationUnit)],
        _prepared: &mut [Option<crate::prepared::PreparedGenerate>],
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
        _prepared: crate::prepared::PreparedGenerate,
        _symbols: &SymbolTable,
    ) -> Result<(), CompileError> {
        let message = "generate_emit unsupported".to_string();
        Err(CompileError::SubCompilerFailed {
            stage: Stage::Generate,
            source: source.name.clone(),
            records: vec![subcompiler_failure_record(
                Stage::Generate,
                &source.name,
                &message,
            )],
            message,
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
pub trait PreLink: Send {
    /// Returns `true` if more sources were injected (run again).
    fn run(&mut self, sources: &mut Vec<Source>, units: &mut Vec<CompilationUnit>) -> bool;
    fn post_run(&mut self, units: &mut Vec<CompilationUnit>);
    /// Source-path overlap warnings (`SourcePath.displayWarnings`,
    /// `SourcePath.java:601-605`) for the driver to surface at
    /// compile start (`CompilerAPI.java:1449-1452`); default none.
    fn source_path_warnings(&self) -> Vec<String> {
        Vec::new()
    }
    /// Typed records behind [`Self::source_path_warnings`].
    fn source_path_warning_records(&self) -> Vec<crate::ReportedRecord> {
        Vec::new()
    }
}

/// No-op pre-link used when no `PreLink` is configured.
pub struct NoPreLink;

impl PreLink for NoPreLink {
    fn run(&mut self, _sources: &mut Vec<Source>, _units: &mut Vec<CompilationUnit>) -> bool {
        false
    }
    fn post_run(&mut self, _units: &mut Vec<CompilationUnit>) {}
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
pub trait PreCompileExtension: Send + Sync {
    fn run(&self, inputs: &mut PreCompileInputs<'_>);
}

// The `Benchmark` timing hook lives in `benchmark.rs` (`Benchmark.java`).

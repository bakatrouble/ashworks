//! Compiler slot/stage enums: the dispatch vocabulary shared by
//! the driver, the prelink/resolve layers, and the language
//! adapters. (Extracted from `flex-compiler-core`'s `api` module
//! in the FLEX-289 split; the driver re-exports both names.)

use crate::mime;
use crate::{CompilationUnit, Source};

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
}

/// No-op pre-link used when no `PreLink` is configured.
pub struct NoPreLink;

impl PreLink for NoPreLink {
    fn run(&mut self, _sources: &mut Vec<Source>, _units: &mut Vec<CompilationUnit>) -> bool {
        false
    }
    fn post_run(&mut self, _units: &mut Vec<CompilationUnit>) {}
}

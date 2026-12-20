//! Driver knobs and failure modes (`CompilerConfiguration` slice + `CompilerAPI` errors).

use std::path::PathBuf;

use crate::Stage;

/// Driver knobs relevant to scheduling. Mirrors the subset of
/// `CompilerConfiguration` that changes `CompilerAPI` behavior:
/// `conservative` (batch1), `strict` (import/expression checks),
/// `benchmarkCompilerDetails`, error cap.
#[derive(Debug, Clone)]
pub struct CompileConfig {
    /// `-conservative`: use `batch1` (stage barriers) instead of `batch2`.
    pub conservative: bool,
    pub strict: bool,
    /// `compiler.show-actionscript-warnings`
    /// (`CompilerConfiguration.warnings()`,
    /// `common/CompilerConfiguration.java:1593-1600`, field
    /// `ascWarnings`): with `strict`, gates batch1's early
    /// `resolveExpression` (`CompilerAPI.java:335-340`). Java field
    /// default false; the flex-config template default is true and
    /// CLIs wire their parsed value here.
    pub warnings: bool,
    /// >0 enables phase `mark`s; >4 enables per-source marks (as in Java).
    pub benchmark_details: u8,
    pub max_errors: usize,
    /// `CompilerConfiguration.factor()` (`:1312-1317`, hidden
    /// `compiler.memory-usage-factor`, default 1000): divides source sizes
    /// in `CompilerAPI.calculateBudget` (`:1050-1062`).
    pub factor: u32,
    /// Opt-in persistent per-unit cache directory (see
    ///). `None` (the default) disables
    /// the cache entirely: compiles behave exactly as before.
    pub incremental_cache_dir: Option<PathBuf>,
    /// Caller-supplied fingerprint of the adapter-affecting options
    /// the driver cannot see (defines, debug/optimize, locales,
    /// source-path, ...). Hashed into every cache key; empty means
    /// "no adapter options beyond the driver knobs above".
    pub incremental_options: String,
    /// Source-path directories `generate` probes by existence or
    /// reads through (MXML package-form classes, named renderer
    /// documents;). Empty = no probes are capturable and
    /// those candidates frame as absent. Cache-key material only;
    /// the adapters keep their own source paths for compilation.
    pub incremental_source_path: Vec<PathBuf>,
    /// Unsaved-buffer source overlays: exact
    /// path -> buffer text for file-backed sources. The driver
    /// applies them as inline text before any adapter reads the
    /// source (roots and PreLink-injected dependencies alike);
    /// empty (the default) keeps every read on disk. Matching is
    /// by [`Source::file_path`]/name path, canonicalized when the
    /// exact spelling misses. Overlay texts join cache keys
    /// through the normal `load_text` hash, so a stale disk entry
    /// can never satisfy an overlaid buffer.
    pub source_overlays: std::collections::BTreeMap<std::path::PathBuf, String>,
    /// Worker count for the parallelizable pipeline stages
    /// (compile-pipeline parallelization ; port-only
    /// knob, no Java counterpart). `1` (the default) is the exact
    /// serial baseline: every stage must produce byte-identical
    /// outputs and diagnostics for any `jobs` value, collected in
    /// input order. Slice 1 wires it into SWC catalog loading
    /// (`SwcLibpath` jobs); adds the batch1 Parse1 barrier.
    pub jobs: usize,
}

impl Default for CompileConfig {
    fn default() -> Self {
        CompileConfig {
            conservative: false,
            strict: false,
            warnings: false,
            benchmark_details: 0,
            max_errors: 100,
            factor: 1000,
            incremental_cache_dir: None,
            incremental_options: String::new(),
            incremental_source_path: Vec::new(),
            source_overlays: std::collections::BTreeMap::new(),
            jobs: 1,
        }
    }
}

/// Structured reason a sub-compiler failed. The CLI picks a recovery path
/// from this, never from a substring of the rendered message.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SubCompilerFailureKind {
    #[default]
    Other,
    /// Xerces fatal error `ContentIllegalInProlog`
    /// (`XMLDocumentScannerMMImpl.java:879`), surfaced to the Flex scanner
    /// at `MxmlScanner.java:852-859`.
    PrologRejected,
}

/// Driver failure modes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileError {
    NoCompilerForMime {
        source: String,
        mime: String,
    },
    SubCompilerFailed {
        stage: Stage,
        source: String,
        message: String,
        kind: SubCompilerFailureKind,
    },
    /// Error cap exceeded (`CompilerAPI.tooManyErrors`,
    /// `CompilerAPI.java:4851-4853`): `count` is the cumulative
    /// diagnostic count and `errors` every recorded failure in
    /// record order, so callers can surface each one individually
    /// instead of collapsing them into the count.
    TooManyErrors {
        count: usize,
        errors: Vec<CompileError>,
    },
    /// Several recorded failures below the cap (batch settle):
    /// `count` is the cumulative diagnostic count and `errors`
    /// every recorded failure in record order.
    MultipleFailures {
        count: usize,
        errors: Vec<CompileError>,
    },
    ForcedStop,
    PreLinkFailed(String),
    /// Pre-rendered reference-shaped diagnostics (exact stderr body plus
    /// the `Error:` line count for the exit code). Used for Batik-fidelity
    /// CSS diagnostics and `[Embed]` transcoding errors, which the generic
    /// `{target}: Error: {message}` shape cannot express.
    ReportedDiagnostics {
        source: String,
        body: String,
        errors: usize,
    },
}

// Manual impls (not thiserror): some variants carry a field named `source`
// (the originating file path, a `String`), which thiserror always treats as
// the implied `#[source]` error field — it cannot compile as-is.
impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompileError::NoCompilerForMime { source, mime } => {
                write!(f, "no sub-compiler supports {mime} ({source})")
            }
            CompileError::SubCompilerFailed {
                stage,
                source,
                message,
                ..
            } => {
                write!(f, "{stage:?} failed for {source}: {message}")
            }
            CompileError::TooManyErrors { count, .. } => {
                write!(f, "too many errors ({count})")
            }
            // A multi-failure settle displays every recorded failure
            // (never a collapsed count).
            CompileError::MultipleFailures { errors, .. } => {
                for (index, entry) in errors.iter().enumerate() {
                    if index > 0 {
                        write!(f, "; ")?;
                    }
                    write!(f, "{entry}")?;
                }
                Ok(())
            }
            CompileError::ForcedStop => write!(f, "compilation forced to stop"),
            CompileError::PreLinkFailed(m) => write!(f, "pre-link failed: {m}"),
            CompileError::ReportedDiagnostics { body, .. } => write!(f, "{body}"),
        }
    }
}

impl std::error::Error for CompileError {}

impl CompileError {
    /// The recorded failures carried by an aggregate bail/settle
    /// (`count` plus the failures in record order), or `None` for
    /// a single-failure shape.
    #[must_use]
    pub fn recorded_failures(&self) -> Option<(usize, &[CompileError])> {
        match self {
            CompileError::TooManyErrors { count, errors }
            | CompileError::MultipleFailures { count, errors } => Some((*count, errors)),
            _ => None,
        }
    }
}

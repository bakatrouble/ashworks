//! Driver knobs and failure modes (`CompilerConfiguration` slice + `CompilerAPI` errors).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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
    /// Opt-in persistent per-unit cache directory. `None`
    /// (the default) disables
    /// the cache entirely: compiles behave exactly as before.
    pub incremental_cache_dir: Option<PathBuf>,
    /// Caller-supplied fingerprint of the adapter-affecting options
    /// the driver cannot see (defines, debug/optimize, locales,
    /// source-path, ...). Hashed into every cache key; empty means
    /// "no adapter options beyond the driver knobs above".
    pub incremental_options: String,
    /// Source-path directories `generate` probes by existence or
    /// reads through (MXML package-form classes, named renderer
    /// documents). Empty = no probes are capturable and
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
    pub source_overlays: std::collections::BTreeMap<PathBuf, String>,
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

/// Severity of a [`ReportedRecord`] (mirrors the driver and facade
/// severity enums without a cross-crate dependency).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportedSeverity {
    Error,
    Warning,
}

/// Stable kebab-case ids for structured records that do not come from
/// an `AscCode` rule (adapter, CLI, link/config and validation
/// diagnostics). Never derived by matching message text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportedCode {
    /// Free-form fallback for diagnostics without a narrower family.
    Diagnostic,
    Usage,
    Config,
    Link,
    Validation,
    UnsupportedFile,
    MissingSource,
    MxmlParse,
    MxmlValidation,
    MxmlScriptSource,
    GeneratedCode,
    Embed,
    Binding,
    Fxg,
    I18n,
    Css,
    ResourceBundle,
    PreLink,
    Output,
    Xfl,
    DeprecationWarning,
    BindableWarning,
    RemoteClassAlias,
    CompilerFailure,
}

impl ReportedCode {
    /// Stable lowercase rule id for machine-readable diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Diagnostic => "diagnostic",
            Self::Usage => "usage",
            Self::Config => "config",
            Self::Link => "link",
            Self::Validation => "validation",
            Self::UnsupportedFile => "unsupported-file",
            Self::MissingSource => "missing-source",
            Self::MxmlParse => "mxml-parse",
            Self::MxmlValidation => "mxml-validation",
            Self::MxmlScriptSource => "mxml-script-source",
            Self::GeneratedCode => "generated-code",
            Self::Embed => "embed",
            Self::Binding => "binding",
            Self::Fxg => "fxg",
            Self::I18n => "i18n",
            Self::Css => "css",
            Self::ResourceBundle => "resource-bundle",
            Self::PreLink => "prelink",
            Self::Output => "output",
            Self::Xfl => "xfl",
            Self::DeprecationWarning => "deprecation-warning",
            Self::BindableWarning => "bindable-warning",
            Self::RemoteClassAlias => "remote-class-alias",
            Self::CompilerFailure => "compiler-failure",
        }
    }
}

/// One typed diagnostic emitted next to a
/// [`CompileError::ReportedDiagnostics`] text body (or a
/// [`CompileError::SubCompilerFailed`] message). The text stays the
/// rendering source of truth; callers that surface structured
/// diagnostics consume these records directly instead of re-parsing
/// the rendered stderr. Defined here (not in `ash-driver`) so both the
/// resolver and the driver can carry it without a dependency cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportedRecord {
    /// Source path as printed by the text renderer, when known.
    pub file: Option<String>,
    /// 1-based line, when the diagnostic carries one.
    pub line: Option<u32>,
    /// 1-based column, when the diagnostic carries one.
    pub column: Option<u32>,
    /// Record severity (`Error:` vs `Warning:`).
    pub severity: ReportedSeverity,
    /// Exact text-mode message (without the `Error:` header token).
    pub message: String,
    /// Stable rule id when the source type stamped one.
    pub code: Option<String>,
    /// Offending source character for lexical failures (used by the
    /// modern pretty renderer's placeholder note).
    pub found: Option<char>,
    /// Span label supplied by the typed source (never derived from
    /// message text by the renderer).
    pub label: Option<String>,
    /// Byte-offset span `(start, end)` into `file`'s source, when the
    /// source type carried one (point spans are `(offset, offset)`).
    pub byte_span: Option<(usize, usize)>,
}

/// Typed record for one `SubCompilerFailed` failure: the legacy
/// `{stage:?} failed for {source}: {message}` text with the stable
/// `compiler-failure` code.
#[must_use]
pub fn subcompiler_failure_record(stage: Stage, source: &str, message: &str) -> ReportedRecord {
    ReportedRecord {
        file: Some(source.to_string()),
        line: None,
        column: None,
        severity: ReportedSeverity::Error,
        message: format!("{stage:?} failed for {source}: {message}"),
        code: Some(ReportedCode::CompilerFailure.as_str().to_string()),
        found: None,
        label: None,
        byte_span: None,
    }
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
        /// Structured records for diagnostics embedded in `message`
        /// (empty for failures that only render text yet).
        records: Vec<ReportedRecord>,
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
        /// Structured records for the diagnostics in `body`, when the
        /// emitting stage had typed diagnostics (empty for stages that
        /// only render text yet).
        records: Vec<ReportedRecord>,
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

    /// Append the structured records carried by this failure (and any
    /// aggregate's children) to `out`.
    pub fn collect_reported_records(&self, out: &mut Vec<ReportedRecord>) {
        match self {
            CompileError::NoCompilerForMime { source, mime } => {
                out.push(ReportedRecord {
                    file: Some(source.clone()),
                    line: None,
                    column: None,
                    severity: ReportedSeverity::Error,
                    message: format!("no sub-compiler supports {mime} ({source})"),
                    code: Some(ReportedCode::CompilerFailure.as_str().to_string()),
                    found: None,
                    label: None,
                    byte_span: None,
                });
            }
            CompileError::PreLinkFailed(message) => {
                out.push(ReportedRecord {
                    file: None,
                    line: None,
                    column: None,
                    severity: ReportedSeverity::Error,
                    message: format!("pre-link failed: {message}"),
                    code: Some(ReportedCode::PreLink.as_str().to_string()),
                    found: None,
                    label: None,
                    byte_span: None,
                });
            }
            CompileError::ForcedStop => {
                out.push(ReportedRecord {
                    file: None,
                    line: None,
                    column: None,
                    severity: ReportedSeverity::Error,
                    message: "compilation forced to stop".to_string(),
                    code: Some(ReportedCode::CompilerFailure.as_str().to_string()),
                    found: None,
                    label: None,
                    byte_span: None,
                });
            }
            CompileError::ReportedDiagnostics { records, .. }
            | CompileError::SubCompilerFailed { records, .. } => {
                out.extend(records.iter().cloned());
            }
            CompileError::TooManyErrors { errors, .. }
            | CompileError::MultipleFailures { errors, .. } => {
                for entry in errors {
                    entry.collect_reported_records(out);
                }
            }
        }
    }
}

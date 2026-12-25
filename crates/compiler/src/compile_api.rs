//! Typed compile API: [`compile_typed`] runs the real
//! pipelines from their parsed config groups — no argv strings, no
//! stderr re-parsing beyond the shared text capture the facade
//! already documents.

use std::path::PathBuf;

use ash_config::LocaleOccurrence;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use crate::compc::args::CompcInvocation;
use crate::compile_api_artifacts::collect_artifacts_memory;
use crate::diagnostics::{Diagnostic, Diagnostics, OUTPUT_UNREADABLE_CODE, Severity};
use crate::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use crate::project::{Project, TargetKind};

pub use crate::compile_api_artifacts::ProgressSink;
pub(crate) use crate::compile_api_artifacts::{ArtifactSink, collect_artifacts, write_primary};
use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, run_parsed_typed};
use crate::mxmlc::cli::help::HELP_SUFFIX;
use crate::mxmlc::cli::help::start_message;

/// The typed configuration of one compile: the derive groups the
/// pipelines consume post-parse (the full 103-row mxmlc / 31-row
/// compc surfaces, `OptionDef`-tabled in `flex-config`).
#[derive(Debug, Clone)]
#[expect(
    clippy::large_enum_variant,
    reason = "requests are owned and passed by reference; boxing would leak into every constructor"
)]
pub enum CompileConfig {
    /// Application groups (`mxmlc` pipeline).
    Application(MxmlcArgs),
    /// Library groups (`compc` pipeline).
    Library(CompcInvocation),
}

impl Default for CompileConfig {
    fn default() -> Self {
        Self::Application(MxmlcArgs::default())
    }
}

impl CompileConfig {
    /// Which pipeline this config runs through.
    #[must_use]
    pub const fn kind(&self) -> TargetKind {
        match self {
            Self::Application(_) => TargetKind::Application,
            Self::Library(_) => TargetKind::Library,
        }
    }

    /// Whether the groups request check-only mode (no writes).
    #[must_use]
    pub fn check_only(&self) -> bool {
        match self {
            Self::Application(args) => args.is_check_mode(),
            Self::Library(args) => args.is_check_mode(),
        }
    }
}

/// One typed compile request for [`compile_typed`].
#[derive(Debug, Clone, Default)]
pub struct CompileRequest {
    /// Parsed config groups (see [`CompileConfig`]).
    pub config: CompileConfig,
    /// `+name=value` token substitutions (`TokenContext` custom
    /// tokens; the argv entry extracts these from `+token`s).
    pub custom_tokens: Vec<(String, String)>,
    /// Locale occurrences equivalent to the raw-argv scan
    /// (`Some` wins over the parsed-field fallback; `None` derives
    /// from the groups, the hand-built-request rule).
    pub locale_occurrences: Option<Vec<LocaleOccurrence>>,
    /// Unsaved-buffer overlays: `(path, text)`
    /// pairs whose text replaces the on-disk content for matching
    /// sources during the compile (the LSP project-check seam).
    /// Application compiles only — library requests with overlays
    /// are rejected (the compc pipeline has no source seam).
    pub source_overlays: Vec<(PathBuf, String)>,
    /// Opt-in build-progress reporting (see
    /// [`ash_driver::BuildProgressSink`]); the empty
    /// default leaves the compile untouched — no phase,
    /// count, or output changes.
    pub progress: ProgressSink,
}

impl CompileRequest {
    /// An application request from parsed `mxmlc` groups.
    #[must_use]
    pub fn application(args: MxmlcArgs) -> Self {
        Self {
            config: CompileConfig::Application(args),
            ..Self::default()
        }
    }

    /// A library request from parsed `compc` groups.
    #[must_use]
    pub fn library(args: CompcInvocation) -> Self {
        Self {
            config: CompileConfig::Library(args),
            ..Self::default()
        }
    }

    /// The typed request equivalent to a [`Project`] (only built
    /// when the project needs no argv escape hatch; see
    /// [`crate::compile`]).
    #[must_use]
    pub(crate) fn from_project(project: &Project) -> Self {
        match project.kind {
            TargetKind::Application => Self::application(project.application_groups()),
            TargetKind::Library => Self::library(project.library_groups()),
        }
    }
}

/// What kind of file an [`Artifact`] carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArtifactKind {
    /// Application SWF.
    Swf,
    /// Library SWC archive.
    Swc,
    /// `library.swf` payload of a library directory output.
    LibrarySwf,
    /// `catalog.xml` of a library directory output.
    CatalogXml,
    /// Auxiliary file of a library directory output (included
    /// files / resource-bundle payloads).
    AuxiliaryFile,
    /// `--dump-config` resolved-configuration dump.
    DumpConfig,
}

/// One output of a successful compile, in memory. The typed entry
/// captures primary outputs through an [`ArtifactSink`] (no disk
/// write); the legacy argv/disk entries keep the
/// pipelines' disk writes and read the bytes back.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Artifact {
    /// Where the pipeline wrote it (`None` only for future
    /// no-disk kinds; always `Some` today).
    pub path: Option<PathBuf>,
    /// Exact bytes written (empty in check-only mode).
    pub bytes: Vec<u8>,
    pub kind: ArtifactKind,
}

/// Successful typed compile: artifacts in memory plus the same
/// captured text and structured diagnostics as the argv facade.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CompileResult {
    /// Primary output first (per-target outputs for multi-target
    /// application runs), then any secondary files (`--dump-config`).
    pub artifacts: Vec<Artifact>,
    /// Warnings captured from the successful run, in emission order.
    pub diagnostics: Vec<Diagnostic>,
    /// Verbatim captured stdout (Loading lines, progress, banner).
    pub stdout: String,
    /// Verbatim captured stderr (warnings, verbatim).
    pub stderr: String,
    /// Numeric exit code (0 on this path, by construction).
    pub exit_code: u8,
    /// Whether this was a `--check` run (no writes performed).
    pub check_only: bool,
}

/// Compile a typed request end-to-end through the real pipelines.
///
/// Watch mode, version/help exits and the `--project` /
/// `--convert-config` front-end modes are rejected with
/// [`crate::INVALID_REQUEST_CODE`] before compiling (they stay on
/// the argv entries); everything else runs the pipeline's own
/// post-parse driver.
///
/// # Errors
///
/// Same [`Diagnostics`] contract as [`crate::compile`].
pub fn compile_typed(req: &CompileRequest) -> Result<CompileResult, Diagnostics> {
    compile_typed_with_sink(req, Some(&ArtifactSink::new()))
}

/// Same core with the legacy disk emission: the argv/`Project`
/// seams keep the pipelines' file writes (their consumers read
/// the written files) and recover bytes by read-back.
pub(crate) fn compile_typed_disk(req: &CompileRequest) -> Result<CompileResult, Diagnostics> {
    compile_typed_with_sink(req, None)
}

fn compile_typed_with_sink(
    req: &CompileRequest,
    sink: Option<&ArtifactSink>,
) -> Result<CompileResult, Diagnostics> {
    validate(req)?;
    let (exit_code, stdout, stderr, records) = run_typed(req, sink);
    if exit_code != 0 {
        return Err(Diagnostics::from_records(
            exit_code, stdout, stderr, &records,
        ));
    }
    let diagnostics: Vec<Diagnostic> = Diagnostics::records_from_records(&records);
    let check_only = req.config.check_only();
    let collected = match sink {
        Some(sink) => {
            let captured = sink.take_captured();
            collect_artifacts_memory(&req.config, &captured, check_only)
        }
        None => collect_artifacts(&req.config, check_only),
    };
    let artifacts = match collected {
        Ok(artifacts) => artifacts,
        Err((message, path)) => {
            let mut all = Diagnostics::from_parts(diagnostics, 1, stdout, stderr);
            all.push(Diagnostic {
                file: path.map(|p| p.to_string_lossy().into_owned()),
                line: None,
                column: None,
                severity: Severity::Error,
                message,
                code: Some(OUTPUT_UNREADABLE_CODE.to_string()),
                byte_span: None,
                label: None,
                found: None,
            });
            return Err(all);
        }
    };
    Ok(CompileResult {
        artifacts,
        diagnostics,
        stdout,
        stderr,
        exit_code,
        check_only,
    })
}

/// Structural typed-request validation (front-end modes, watch)
/// plus the one argv-parse error with a typed analogue
/// (`compiler.define` arity, driver-shaped capture).
fn validate(req: &CompileRequest) -> Result<(), Diagnostics> {
    let invalid = Diagnostics::invalid_request;
    match &req.config {
        CompileConfig::Application(args) => {
            if args.is_watch_mode() {
                return Err(invalid(
                    "watch mode is not a one-shot compile; use ash_compiler::mxmlc::cli::run",
                ));
            }
            if args.invocation.version || !args.invocation.help.is_empty() {
                return Err(invalid(
                    "version/help are front-end exits, not compiles; use the argv entry points",
                ));
            }
            if args.invocation.project.is_some() {
                return Err(invalid(
                    "ashworks.toml project resolution is a front-end mode; pass resolved groups",
                ));
            }
            if !args.invocation.convert_config.is_empty() {
                return Err(invalid(
                    "--convert-config is a front-end mode; use ash_compiler::compile_argv",
                ));
            }
            for value in args.compiler.define_values() {
                let got = value
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .count();
                if got != 2 {
                    let block = DiagnosticBlock::file_line(
                        "command line",
                        ReportedSeverity::Error,
                        format!(
                            "configuration variable 'compiler.define' expected 2 argument(s), got {got}"
                        ),
                    )
                    .with_code(ReportedCode::Usage);
                    let stderr = format!("{}\n{HELP_SUFFIX}", block.render());
                    let record = block.into_record();
                    return Err(Diagnostics::from_records(
                        1,
                        start_message(),
                        stderr,
                        &[record],
                    ));
                }
            }
        }
        CompileConfig::Library(args) => {
            if !req.source_overlays.is_empty() {
                return Err(invalid(
                    "source overlays are not supported for library compiles (no compc source seam)",
                ));
            }
            if args.is_watch_mode() {
                return Err(invalid(
                    "watch mode is not a one-shot compile; use ash_compiler::compc::run",
                ));
            }
            if args.version || args.help {
                return Err(invalid(
                    "version/help are front-end exits, not compiles; use the argv entry points",
                ));
            }
        }
    }
    Ok(())
}

/// Run the post-parse pipeline body with in-memory writers, collecting
/// typed diagnostics carried by driver failures.
fn run_typed(
    req: &CompileRequest,
    sink: Option<&ArtifactSink>,
) -> (u8, String, String, Vec<ash_resolve::ReportedRecord>) {
    let mut stdout = String::new();
    let mut stderr = String::new();
    let overlays: std::collections::BTreeMap<PathBuf, String> =
        req.source_overlays.iter().cloned().collect();
    let records = DiagnosticCollector::new();
    let code = match &req.config {
        CompileConfig::Application(args) => run_parsed_typed(
            args,
            &req.custom_tokens,
            req.locale_occurrences.as_deref(),
            crate::mxmlc::cli::driver_typed::TypedSeams {
                sink,
                overlays: Some(&overlays),
                progress: req.progress.as_option(),
                records: Some(&records),
            },
            &mut stdout,
            &mut stderr,
        ),
        CompileConfig::Library(args) => crate::compc::run_parsed_typed(
            args,
            sink,
            req.progress.as_option(),
            Some(&records),
            &mut stdout,
            &mut stderr,
        ),
    };
    (
        crate::compile::exit_code_of(code),
        stdout,
        stderr,
        records.take(),
    )
}

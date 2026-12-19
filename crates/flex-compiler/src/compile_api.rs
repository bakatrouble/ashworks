//! Typed compile API (FLEX-304): [`compile_typed`] runs the real
//! pipelines from their parsed config groups — no argv strings, no
//! stderr re-parsing beyond the shared text capture the facade
//! already documents. Design, gap list and carve-outs:
//! `docs/workflow/compile-api-spike.md`.

use std::path::PathBuf;

use flex_config::LocaleOccurrence;

use crate::compc::args::CompcArgs;
use crate::compile_api_artifacts::{app_primary_paths, collect_artifacts_memory, lib_primary};
use crate::diagnostics::{Diagnostic, Diagnostics, OUTPUT_UNREADABLE_CODE, Severity};
use crate::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs;
use crate::project::{Project, TargetKind};

pub(crate) use crate::compile_api_artifacts::{ArtifactSink, write_primary};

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
    Library(CompcArgs),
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
    /// Unsaved-buffer overlays (FLEX-316 slice 3): `(path, text)`
    /// pairs whose text replaces the on-disk content for matching
    /// sources during the compile (the LSP project-check seam).
    /// Application compiles only — library requests with overlays
    /// are rejected (the compc pipeline has no source seam).
    pub source_overlays: Vec<(PathBuf, String)>,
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
    pub fn library(args: CompcArgs) -> Self {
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
            TargetKind::Application => Self::application(project.application_args()),
            TargetKind::Library => Self::library(project.library_args()),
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
/// write, FLEX-316 slice 1); the legacy argv/disk entries keep the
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
    compile_typed_inner(req, Some(&ArtifactSink::new()))
}

/// Same core with the legacy disk emission: the argv/`Project`
/// seams keep the pipelines' file writes (their consumers read
/// the written files) and recover bytes by read-back.
pub(crate) fn compile_typed_disk(req: &CompileRequest) -> Result<CompileResult, Diagnostics> {
    compile_typed_inner(req, None)
}

fn compile_typed_inner(
    req: &CompileRequest,
    sink: Option<&ArtifactSink>,
) -> Result<CompileResult, Diagnostics> {
    validate(req)?;
    let (exit_code, stdout, stderr) = run_typed(req, sink);
    if exit_code != 0 {
        return Err(Diagnostics::from_capture(exit_code, stdout, stderr));
    }
    let diagnostics: Vec<Diagnostic> = flex_driver::structdiag::parse_text_diagnostics(&stderr)
        .iter()
        .map(Diagnostic::from)
        .collect();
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
                    "watch mode is not a one-shot compile; use flex_compiler::mxmlc::cli::run",
                ));
            }
            if args.invocation.version || !args.invocation.help.is_empty() {
                return Err(invalid(
                    "version/help are front-end exits, not compiles; use the argv entry points",
                ));
            }
            if args.invocation.project.is_some() {
                return Err(invalid(
                    "flex.toml project resolution is a front-end mode; pass resolved groups",
                ));
            }
            if !args.invocation.convert_config.is_empty() {
                return Err(invalid(
                    "--convert-config is a front-end mode; use flex_compiler::compile_argv",
                ));
            }
            for value in args.compiler.define_values() {
                let got = value
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .count();
                if got != 2 {
                    return Err(Diagnostics::from_capture(
                        1,
                        crate::mxmlc::cli::help::start_message(),
                        format!(
                            "command line: Error: configuration variable 'compiler.define' expected 2 argument(s), got {got}\n{}",
                            crate::mxmlc::cli::help::HELP_SUFFIX
                        ),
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
                    "watch mode is not a one-shot compile; use flex_compiler::compc::run",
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

/// Run the post-parse pipeline body with in-memory writers.
fn run_typed(req: &CompileRequest, sink: Option<&ArtifactSink>) -> (u8, String, String) {
    let mut stdout = String::new();
    let mut stderr = String::new();
    let overlays: std::collections::BTreeMap<PathBuf, String> =
        req.source_overlays.iter().cloned().collect();
    let code = match &req.config {
        CompileConfig::Application(args) => crate::mxmlc::cli::driver_typed::run_parsed_typed(
            args,
            &req.custom_tokens,
            req.locale_occurrences.as_deref(),
            sink,
            Some(&overlays),
            &mut stdout,
            &mut stderr,
        ),
        CompileConfig::Library(args) => {
            crate::compc::run_parsed_typed(args, sink, &mut stdout, &mut stderr)
        }
    };
    (crate::compile::exit_code_of(code), stdout, stderr)
}

/// Read back the outputs a successful run wrote. The first
/// primary artifact must be readable (the facade's
/// `OUTPUT_UNREADABLE` rule); later multi-target entries that
/// vanished are skipped rather than failing the compile.
fn collect_artifacts(
    config: &CompileConfig,
    check_only: bool,
) -> Result<Vec<Artifact>, (String, Option<PathBuf>)> {
    match config {
        CompileConfig::Application(args) => {
            let mut artifacts = Vec::new();
            for (index, path) in app_primary_paths(args).into_iter().enumerate() {
                if check_only {
                    artifacts.push(Artifact {
                        path: Some(path),
                        bytes: Vec::new(),
                        kind: ArtifactKind::Swf,
                    });
                    continue;
                }
                match crate::compile::read_output_bytes(&path) {
                    Ok(bytes) => artifacts.push(Artifact {
                        path: Some(path),
                        bytes,
                        kind: ArtifactKind::Swf,
                    }),
                    Err(message) => {
                        if index == 0 {
                            return Err((message, Some(path)));
                        }
                    }
                }
            }
            if let Some(dump) = &args.output_extras.dump_config
                && let Ok(bytes) = std::fs::read(dump)
            {
                artifacts.push(Artifact {
                    path: Some(dump.clone()),
                    bytes,
                    kind: ArtifactKind::DumpConfig,
                });
            }
            Ok(artifacts)
        }
        CompileConfig::Library(args) => {
            let Some((path, kind)) = lib_primary(args) else {
                return Ok(Vec::new());
            };
            if check_only {
                return Ok(vec![Artifact {
                    path: Some(path),
                    bytes: Vec::new(),
                    kind,
                }]);
            }
            match crate::compile::read_output_bytes(&path) {
                Ok(bytes) => Ok(vec![Artifact {
                    path: Some(path),
                    bytes,
                    kind,
                }]),
                Err(message) => Err((message, Some(path))),
            }
        }
    }
}

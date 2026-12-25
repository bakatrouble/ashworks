//! Multi-target invocations: one `mxmlc` process compiles N application
//! targets (`--target=<source>[=<output>]`, repeatable), sharing the
//! immutable loads (resolved config, namespace manifests, theme
//! resolution, the assembled SWC libpath, link-side framework inputs)
//! instead of paying them per compile. See
//! for the full semantics; this module owns the spec types, the
//! per-invocation shared-load cache, CLI validation, and the run loop
//! with Java-style exit-code aggregation (exit == total `Error:`
//! count across targets, modulo the OS byte width). Application
//! targets compile on the cached movie pool at every `jobs`
//! (`1` = pool of one worker; , always
//! pool, never the caller thread); per-target stdout/stderr
//! buffers are collected indexed by spec position and replayed
//! in argv order, so outputs, diagnostics order and the exit
//! aggregation are identical at every `jobs` value. Singletons
//! and kept-generated-sources mode run the per-target loop
//! sequentially on a pool worker (kept sources write per-class
//! files into a shared `generated/` dir, whose last-writer
//! order is observable).
//! Nested pools are capped (slice 41): the outer pool gets
//! `min(jobs, targets)` workers and each target's inner pipeline
//! jobs are divided by that count, so total pool threads stay
//! within ~`jobs` instead of outer x inner.
//!
//! TOML hand-off seam: the project writer builds per-target
//! project
//! configs behind this same [`TargetSpec`]/`run_targets` surface, so a
//! project file can feed the invocation-level mechanism unchanged.

use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;

use ash_config::{FlexConfig, TokenContext};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::compile::{CompileRequest, compile_target};
use super::driver_typed::{DiagnosticCollector, collect_block};
use crate::mxmlc::movie::frame_abcs::cached_pool;

/// Target kind for one [`TargetSpec`]. Only applications compile in
/// multi-target mode v1; library (`.swc`) targets belong to `compc`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TargetKind {
    /// Flex application movie (`.swf` output).
    #[default]
    Application,
    /// Library archive (`.swc` output); rejected per-target in
    /// multi-target mode (single-target `compc` is untouched).
    Library,
}

/// One build target within a multi-target invocation: a file-spec plus
/// its optional explicit output. `output: None` derives the output from
/// the source path (or takes the shared `-output` for a lone target).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSpec {
    pub source: String,
    pub output: Option<String>,
    pub kind: TargetKind,
}

impl TargetSpec {
    /// Plain application target (no explicit output, no kind prefix).
    #[must_use]
    pub fn application(source: impl Into<String>) -> Self {
        TargetSpec {
            source: source.into(),
            output: None,
            kind: TargetKind::Application,
        }
    }

    /// Parse one `--target` value: `[kind:]<source>[=<output>]` where
    /// `kind` is the reserved prefix `app:` or `library:` (default
    /// `app:`). Source and output split at the first `=`; empty parts
    /// are malformed. Paths containing `=` or starting with a reserved
    /// prefix belong to single-target (positional) mode.
    pub fn parse(value: &str) -> Result<Self, &'static str> {
        let (kind, rest) = if let Some(rest) = value.strip_prefix("library:") {
            (TargetKind::Library, rest)
        } else if let Some(rest) = value.strip_prefix("app:") {
            (TargetKind::Application, rest)
        } else {
            (TargetKind::Application, value)
        };
        if rest.is_empty() {
            return Err("expected <source>[=<output>]");
        }
        match rest.split_once('=') {
            None => Ok(TargetSpec {
                source: rest.to_string(),
                output: None,
                kind,
            }),
            Some((source, output)) if source.is_empty() || output.is_empty() => {
                Err("expected <source>[=<output>]")
            }
            Some((source, output)) => Ok(TargetSpec {
                source: source.to_string(),
                output: Some(output.to_string()),
                kind,
            }),
        }
    }

    /// The output path this target writes when no explicit output was
    /// given: the source with a `.swf` extension (the shared-config
    /// `<output>` intentionally does not apply across targets).
    #[must_use]
    pub fn resolved_output(&self) -> String {
        match &self.output {
            Some(output) => output.clone(),
            None => Path::new(&self.source)
                .with_extension("swf")
                .to_string_lossy()
                .into_owned(),
        }
    }
}

/// Numeric value of an [`ExitCode`] (std exposes no accessor; compare
/// against the 256 constructible values). Used to aggregate per-target
/// error counts into the invocation exit code.
pub(crate) fn exit_value(code: ExitCode) -> u32 {
    (0..=255u16)
        .find(|&n| code == ExitCode::from(u8::try_from(n).unwrap_or(u8::MAX)))
        .map_or(1, u32::from)
}

/// Validate the `--target` raw values against the rest of the CLI
/// surface and build the specs. Invocation-shape failures print
/// `StartMessage` + one `command line: Error:` line + the help suffix
/// (the reference config-error shape) and exit 1 before any compile.
pub(crate) fn validate_target_specs(
    parsed: &MxmlcArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<Vec<TargetSpec>, ExitCode> {
    fn fail(
        stdout: &mut dyn std::fmt::Write,
        stderr: &mut dyn std::fmt::Write,
        message: String,
        records: Option<&DiagnosticCollector>,
    ) -> ExitCode {
        let block = DiagnosticBlock::file_line("command line", ReportedSeverity::Error, message)
            .with_code(ReportedCode::Usage);
        let _ = write!(stdout, "{}", super::help::start_message());
        let _ = write!(stderr, "{}\n{}", block.render(), super::help::HELP_SUFFIX);
        collect_block(records, &block);
        ExitCode::from(1)
    }
    if !parsed.file_specs.is_empty() {
        return Err(fail(
            stdout,
            stderr,
            "--target may not be combined with file-spec arguments".to_string(),
            records,
        ));
    }
    let mut specs = Vec::with_capacity(parsed.output_extras.target.len());
    for raw in &parsed.output_extras.target {
        match TargetSpec::parse(raw) {
            Ok(spec) => specs.push(spec),
            Err(why) => {
                let message = format!("invalid --target '{raw}': {why}");
                return Err(fail(stdout, stderr, message, records));
            }
        }
    }
    if parsed.output.output.is_some() && (specs.len() > 1 || specs[0].output.is_some()) {
        return Err(fail(
            stdout,
            stderr,
            "--output may not be combined with --target=<source>=<output>".to_string(),
            records,
        ));
    }
    if parsed.output_extras.link_report.is_some() && specs.len() > 1 {
        return Err(fail(
            stdout,
            stderr,
            "-link-report may not be used with multiple --target targets".to_string(),
            records,
        ));
    }
    let mut outputs: Vec<String> = Vec::with_capacity(specs.len());
    for spec in &specs {
        let output = spec.resolved_output();
        if outputs.contains(&output) {
            let message = format!("duplicate --target output '{output}'");
            return Err(fail(stdout, stderr, message, records));
        }
        outputs.push(output);
    }
    Ok(specs)
}

/// Compile every spec in argv order against the shared resolved
/// config, attempting all targets even when some fail. Per-target
/// stdout/stderr are buffered and replayed verbatim in argv order
/// (so each target's stream matches a separate invocation; the
/// config `Loading` lines were already printed once by the driver;
/// completion order never surfaces). The process exit code is the
/// total per-target error count modulo 256, mirroring the Java
/// `exit == #Error: lines` rule composed over targets. Library
/// targets count one error each and are skipped.
///
/// Compiles always execute on the resolved cached pool
/// (no caller-thread path at any `jobs`): with at
/// least two application targets and no kept-generated-sources
/// writes they run concurrently (slice 40; the indexed collect
/// makes replay order = argv order regardless of completion
/// order, shared loads build once behind the `SharedLoads`
/// mutex); otherwise the per-target loop runs sequentially
/// on a pool worker (shared `generated/` last-writer order is
/// observable — slice 40 — and a single target is trivial).
/// Each concurrently-run target's inner pipeline jobs are
/// capped to `ceil(jobs / outer_workers)` via a cloned args
/// (slice 41), so nested pools (driver/linker/optimizer
/// inside a target compile) cannot oversubscribe:
/// outer x inner <= jobs + outer.
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors CompileRequest threading; grouping would churn the single call site"
)]
pub(crate) fn run_targets(
    specs: &[TargetSpec],
    config: &FlexConfig,
    config_texts: &[String],
    config_paths: &[String],
    tokens: &TokenContext,
    args: &MxmlcArgs,
    sink: Option<&crate::compile_api::ArtifactSink>,
    overlays: Option<&std::collections::BTreeMap<std::path::PathBuf, String>>,
    progress: Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    records: Option<&DiagnosticCollector>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let shared = Mutex::new(super::shared_loads::SharedLoads::default());
    let jobs = args.effective_jobs();
    let (pool, inner, sequential) = target_execution(specs, config, args, jobs);
    let divided_args = (!sequential).then(|| args_with_capped_jobs(args, inner));
    let target_args: &MxmlcArgs = divided_args.as_ref().unwrap_or(args);
    let compile_one = |spec: &TargetSpec| {
        compile_spec(
            spec,
            config,
            config_texts,
            config_paths,
            tokens,
            target_args,
            &shared,
            sink,
            overlays,
            progress,
            specs.len() > 1,
        )
    };
    let results: Vec<(String, String, u32, Vec<ash_resolve::ReportedRecord>)> =
        pool.install(|| {
            if sequential {
                specs.iter().map(compile_one).collect()
            } else {
                use rayon::prelude::*;
                specs.par_iter().map(compile_one).collect()
            }
        });
    let mut total_errors: u32 = 0;
    for (out_buf, err_buf, errors, target_records) in &results {
        let _ = write!(stdout, "{out_buf}");
        let _ = write!(stderr, "{err_buf}");
        if let Some(collector) = records {
            collector.extend(target_records.clone());
        }
        total_errors += errors;
    }
    ExitCode::from(u8::try_from(total_errors % 256).unwrap_or(u8::MAX))
}

/// Execution shape for the multi-target loop (always a pool executor — there is no caller-thread path
/// and no admission decline). Concurrent `par_iter` execution
/// requires more than one application target and no
/// kept-generated-sources writes (those land in a shared
/// `generated/` dir where sequential last-writer order is
/// observable — slice 40); every other shape runs the
/// per-target loop sequentially on a pool worker. The
/// persistent cache does not gate either shape: entries write
/// via unique atomic tmp names and the documented
/// last-write-wins index contract (flex-compiler-core cache).
///
/// Returns the pool, the per-target inner jobs cap and the
/// sequential-loop flag (slice 41): outer workers are
/// `min(jobs, applications)` and inner jobs are
/// `ceil(jobs / outer)`, so nested pools inside each target
/// compile (driver stages, SWC loads, linker prepare/emit,
/// optimizer) stay bounded in aggregate instead of
/// multiplying outer x inner (jobs=32 with 8 targets was up
/// to 8 x 32 pool threads before the cap). Sequential shape
/// keeps inner jobs at the full `jobs` (one compile at a time).
fn target_execution(
    specs: &[TargetSpec],
    config: &FlexConfig,
    args: &MxmlcArgs,
    jobs: usize,
) -> (std::sync::Arc<rayon::ThreadPool>, usize, bool) {
    let applications = specs
        .iter()
        .filter(|spec| spec.kind == TargetKind::Application)
        .count();
    let kept_sources = config.compiler.keep_generated_actionscript.value && !args.is_check_mode();
    let pool = cached_pool(crate::resolve_threads(jobs, applications.max(1)));
    if applications <= 1 || kept_sources {
        return (pool, jobs, true);
    }
    let (_, inner) = capped_workers(jobs, applications);
    (pool, inner, false)
}

/// `(outer, inner)` worker counts for nested-pool accounting:
/// outer = `min(jobs, applications)`, inner =
/// `ceil(jobs / outer)`, so `outer * inner` is the smallest
/// multiple-of-outer bound >= jobs. Pure; unit-checked through
/// the jobs=32 multi-target shape.
fn capped_workers(jobs: usize, applications: usize) -> (usize, usize) {
    let outer = jobs.min(applications.max(1));
    (outer, jobs.div_ceil(outer.max(1)))
}

/// Clone the invocation args with `-jobs` replaced by the capped
/// inner count. Every inner jobs consumer (driver config, SWC
/// loaders, linker/optimizer inputs, prelink harvest) reads
/// `args.effective_jobs()` off the per-target `CompileRequest`,
/// so this one clone bounds all nested pools for the target.
/// Output-invariant: jobs only changes scheduling, never
/// collection order (argument unchanged).
fn args_with_capped_jobs(args: &MxmlcArgs, inner: usize) -> MxmlcArgs {
    let mut divided = args.clone();
    divided.compiler.jobs = Some(inner.to_string());
    divided
}

/// One target's buffered outcome: (stdout, stderr, error count).
/// Library targets never compile (one error, fixed line).
#[expect(
    clippy::too_many_arguments,
    reason = "mirrors CompileRequest threading; grouping would churn the single call site"
)]
fn compile_spec(
    spec: &TargetSpec,
    config: &FlexConfig,
    config_texts: &[String],
    config_paths: &[String],
    tokens: &TokenContext,
    args: &MxmlcArgs,
    shared: &Mutex<super::shared_loads::SharedLoads>,
    sink: Option<&crate::compile_api::ArtifactSink>,
    overlays: Option<&std::collections::BTreeMap<std::path::PathBuf, String>>,
    progress: Option<&std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    multi: bool,
) -> (String, String, u32, Vec<ash_resolve::ReportedRecord>) {
    if spec.kind == TargetKind::Library {
        let block = DiagnosticBlock::pathless_error(format!(
            "library targets are not supported in multi-target mode: {}",
            spec.source
        ))
        .with_code(ReportedCode::Usage);
        return (String::new(), block.render(), 1, vec![block.into_record()]);
    }
    let mut out_buf = String::new();
    let mut err_buf = String::new();
    let target_records = DiagnosticCollector::new();
    let code = compile_target(
        &CompileRequest {
            target: &spec.source,
            config,
            tokens,
            args,
            config_texts,
            config_paths,
            link_report: args.output_extras.link_report.as_deref(),
            output_override: spec.output.as_deref(),
            ignore_shared_output: multi && spec.output.is_none(),
            shared: Some(shared),
            sink,
            overlays,
            progress,
            records: Some(&target_records),
        },
        &mut out_buf,
        &mut err_buf,
    );
    (out_buf, err_buf, exit_value(code), target_records.take())
}

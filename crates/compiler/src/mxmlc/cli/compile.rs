//! One file-spec compile request plus the orchestrator: loading line,
//! MIME dispatch, target read, then the stage → drive → assemble phases.
//!
//! Phase bodies live in [`super::stage`], [`super::drive`] and
//! [`super::assemble`]; this file only wires them so each file stays under
//! the layout cap and [`compile_target`] stays readable.

use std::path::Path;
use std::process::ExitCode;

use ash_config::{FlexConfig, TokenContext};
use ash_driver::Benchmark as _;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use super::diagnostics;
use super::{assemble, drive, stage};

/// One file-spec compile request: everything [`compile_target`] needs beyond
/// the already-resolved config (keeps the parameter list small).
pub(crate) struct CompileRequest<'a> {
    pub(crate) target: &'a str,
    pub(crate) config: &'a FlexConfig,
    pub(crate) tokens: &'a TokenContext,
    pub(crate) args: &'a MxmlcArgs,
    pub(crate) config_texts: &'a [String],
    /// Loaded config paths, parallel to `config_texts` (relative
    /// `source-path` entries in a file resolve beside that file).
    pub(crate) config_paths: &'a [String],
    pub(crate) link_report: Option<&'a Path>,
    /// Per-target explicit output (`--target=<source>=<output>`); wins
    /// over the shared `-output`/config output. `None` in legacy
    /// single-target mode.
    pub(crate) output_override: Option<&'a str>,
    /// Multi-target with several targets and no explicit output: the
    /// shared `-output`/config output must not apply (it would send
    /// every target to one path); derive from the target instead.
    pub(crate) ignore_shared_output: bool,
    /// Per-invocation shared immutable loads (multi-target mode);
    /// `None` keeps the legacy per-compile loads untouched.
    pub(crate) shared: Option<&'a std::sync::Mutex<super::shared_loads::SharedLoads>>,
    /// Typed-entry in-memory artifact capture;
    /// `None` = legacy disk writes (argv entries, watch mode).
    pub(crate) sink: Option<&'a crate::compile_api::ArtifactSink>,
    /// Unsaved-buffer overlays by path;
    /// `None` = every source reads from disk (argv/watch paths).
    pub(crate) overlays: Option<&'a std::collections::BTreeMap<std::path::PathBuf, String>>,
    /// Opt-in build-progress sink (typed entry only;
    /// `None` on argv/watch paths keeps those silent).
    pub(crate) progress: Option<&'a std::sync::Arc<dyn ash_driver::BuildProgressSink>>,
    /// Typed-diagnostic collector for driver failures (`None` on the
    /// argv/watch paths, where stderr text stays the only output).
    pub(crate) records: Option<&'a super::driver_typed::DiagnosticCollector>,
}

/// Report one orchestration phase to the progress
/// sink (no-op without one).
pub(crate) fn report_phase(request: &CompileRequest<'_>, phase: ash_driver::BuildPhase) {
    if let Some(sink) = request.progress {
        sink.phase(phase);
    }
}

pub(crate) fn compile_target(
    request: &CompileRequest<'_>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // The loading line is printed by `run()` (it owns config resolution, so
    // it also covers the missing-spec shape); printing it here too would
    // duplicate it.

    // Progress: source discovery/staging opens every target
    // (the XFL branch included; its script closure re-enters
    // the driver, which advances the later phases).
    report_phase(request, ash_driver::BuildPhase::Discovering);

    if super::xfl_target::is_xfl_target(request.target) {
        return super::xfl_target::compile_xfl_target(request, stdout, stderr);
    }

    let Some(mime) = diagnostics::mime_for_target(request.target) else {
        let shown = super::all_warnings::absolutize(request.target);
        let block = DiagnosticBlock::pathless_line(
            ReportedSeverity::Error,
            format!("Unsupported file type: {shown}"),
        )
        .with_code(ReportedCode::UnsupportedFile);
        let _ = writeln!(stderr, "{}", block.render());
        super::driver_typed::collect_block(request.records, &block);
        return ExitCode::from(1);
    };

    // Unsaved-buffer overlay for the target itself:
    // the buffer text stands in for the disk read; the driver
    // applies the same map to every other file-backed source.
    let overlaid = request
        .overlays
        .and_then(|map| map.get(Path::new(request.target)))
        .cloned();
    let text = if let Some(text) = overlaid {
        text
    } else {
        match std::fs::read(request.target) {
            Ok(bytes) => ash_resolve::decode_source_text(&bytes),
            Err(e) => {
                // Reference `Error: unable to open '…'` exits 1 (one `Error:`
                // line → exit 1 under the exit-==count rule; measured against
                // the binary SDK, `mxmlc Missing.mxml` → exit 1).
                let block = DiagnosticBlock::pathless_line(
                    ReportedSeverity::Error,
                    format!("cannot read '{}': {e}", request.target),
                )
                .with_code(ReportedCode::MissingSource);
                let _ = writeln!(stderr, "{}", block.render());
                super::driver_typed::collect_block(request.records, &block);
                return ExitCode::from(1);
            }
        }
    };

    if request.args.compiler.compiler_incremental == Some(true) {
        incremental_notice(request, stdout);
    }

    // Java creates the `Benchmark` + `startTime(PRECOMPILE)` right
    // after configuration processing (`Mxmlc.java:119-123`); the port's
    // config is already resolved by the caller, so creation lands here.
    // Disabled benchmark collapses to `NullBenchmark` (marks no-op,
    // drains empty), keeping every print site unconditional.
    let benchmark_enabled = request.config.benchmark.value;
    let mut timing = ash_driver::TimingBenchmark::new(ash_driver::InstantClock::new());
    if benchmark_enabled {
        timing.start_timed("precompile");
    }
    let mut null_benchmark = ash_driver::NullBenchmark;
    let bench: &mut dyn ash_driver::Benchmark = if benchmark_enabled {
        &mut timing
    } else {
        &mut null_benchmark
    };

    let staged = match stage::stage_inputs(request, &text, stdout, stderr, &mut *bench) {
        Ok(staged) => staged,
        // Sentinel 6 (stage-time config-commit error): `StartMessage` on
        // stdout, exit 1 (reference `processConfigurationException` tail).
        Err(code) if code == ExitCode::from(6) => {
            // Config-commit failures predate benchmark creation in
            // Java (`Mxmlc.java:112-123`): no benchmark lines at all.
            let _ = write!(stdout, "{}", super::help::start_message());
            let _ = write!(stderr, "{}", super::help::HELP_SUFFIX);
            return ExitCode::from(1);
        }
        Err(code) => {
            finish_benchmark_error_path(&mut *bench, stdout, true, !request.args.is_check_mode());
            return code;
        }
    };
    let driven = match drive::run_driver(staged, request, &text, stdout, stderr, &mut *bench) {
        Ok(driven) => driven,
        Err(code) => {
            finish_benchmark_error_path(&mut *bench, stdout, true, !request.args.is_check_mode());
            return code;
        }
    };
    // `-benchmark` Files line (`OutputTime(sources.size())`: staged roots
    // plus the fixed playerglobal/factory/theme sources Java compiles
    // alongside them for a plain file-spec build). Java emits it from
    // `compile`'s finally (`CompilerAPI.java:1671`) as a plain mark.
    // The driver's own `source_count` is deliberately NOT used here:
    // port staging compiles dozens of locale/theme bundle sources
    // Java's count excludes (blessed `Files: 5` for one root), so the
    // calibrated `root_count + 4` stays (residue §10 pin; compc's
    // payload path has no such staging and uses the real count).
    let files = driven.root_count + 4;
    bench.mark_plain(&format!("Files: {files} Time:"));
    for line in bench.drain_lines() {
        let _ = writeln!(stdout, "{line}");
    }
    // `--check`: same stage + drive diagnostics, assembly limited to
    // pre-link validation; no movie link, no writes, no progress line.
    let check = request.args.is_check_mode();
    if !check {
        // Java `startTime(POSTCOMPILE)` after `compile` (`Mxmlc.java:314`).
        bench.start_timed("postcompile");
    }
    let code = if check {
        super::check_validate::validate_only(&driven, request, mime, &text, stdout, stderr)
    } else {
        assemble::link_and_write(&driven, request, mime, &text, stdout, stderr, &mut *bench)
    };
    if !check && code == ExitCode::SUCCESS {
        bench.stop_timed("postcompile");
        for line in bench.drain_lines() {
            let _ = writeln!(stdout, "{line}");
        }
        if let Some(line) = bench.total_line() {
            let _ = writeln!(stdout, "{line}");
        }
        if let Some(line) = bench.memory_line() {
            let _ = writeln!(stdout, "{line}");
        }
    } else if !check {
        // Java finally (`Mxmlc.java:446-457`): on errors the
        // postcompile timer is not stopped, but total/memory print.
        // Pending lines are discarded, not emitted: the only
        // un-drained mark here is assemble's pre-`assemble_movie`
        // `Linking...`, which Java never logs when generate fails.
        finish_benchmark_error_path(&mut *bench, stdout, false, true);
    }
    code
}

/// Error-path benchmark tail (Java `Mxmlc.java:448-457` finally):
/// optionally emit pending marks, then total/memory. Disabled
/// benchmark (`NullBenchmark`) makes every line a no-op.
/// `include_total` is false in `--check` mode (port-only tail
/// suppression, slice 11).
fn finish_benchmark_error_path(
    bench: &mut dyn ash_driver::Benchmark,
    stdout: &mut dyn std::fmt::Write,
    emit_pending: bool,
    include_total: bool,
) {
    let pending = bench.drain_lines();
    if emit_pending {
        for line in pending {
            let _ = writeln!(stdout, "{line}");
        }
    }
    if include_total {
        if let Some(line) = bench.total_line() {
            let _ = writeln!(stdout, "{line}");
        }
        if let Some(line) = bench.memory_line() {
            let _ = writeln!(stdout, "{line}");
        }
    }
}

/// `NS::name,value` define pairs in any config namespace
/// (`-define` / `-compiler.define`), keyed `NS::name`.
pub(crate) fn config_defines(args: &MxmlcArgs) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for value in &args.compiler.define_values() {
        if let Some((ns, rest)) = value.split_once("::")
            && let Some((name, val)) = rest.split_once(',')
        {
            out.push((
                format!("{}::{}", ns.trim(), name.trim()),
                val.trim().to_string(),
            ));
        }
    }
    out
}

/// Output path: explicit `-output`/config wins; otherwise the target with
/// `.exe` under `-projector`, `.swf` otherwise (`Mxmlc.getOutputFile`).
pub(crate) fn derived_output(request: &CompileRequest<'_>) -> String {
    if let Some(output) = request.output_override {
        return output.to_string();
    }
    if !request.ignore_shared_output {
        if let Some(output) = &request.args.output.output {
            return output.clone();
        }
        if let Some(tracked) = &request.config.output {
            return tracked.value.clone();
        }
    }
    let ext = if request.args.dotted.projector.as_ref().is_some_and(|p| {
        Path::new(p).exists()
            || Path::new(&request.tokens.flexlib)
                .join("..")
                .join("bin")
                .join(p)
                .exists()
            || Path::new(&request.tokens.flexlib).join(p).exists()
    }) {
        "exe"
    } else {
        "swf"
    };
    Path::new(request.target)
        .with_extension(ext)
        .to_string_lossy()
        .into_owned()
}

/// `-compiler.incremental` with an existing output (`Mxmlc.mxmlc`
/// incremental load): a missing cache logs its path + reason; an existing
/// cache is always obsolete here (the port never writes a valid one).
fn incremental_notice(request: &CompileRequest<'_>, stdout: &mut dyn std::fmt::Write) {
    let output = derived_output(request);
    if !Path::new(&output).exists() {
        return;
    }
    let cache = format!("{output}.cache");
    if Path::new(&cache).exists() {
        let _ = writeln!(
            stdout,
            "Detected obsolete cache file format. The cache file will not be reused."
        );
        return;
    }
    let shown = match std::env::current_dir() {
        Ok(cwd) if Path::new(&cache).is_relative() => {
            cwd.join(&cache).to_string_lossy().into_owned()
        }
        _ => cache,
    };
    let _ = writeln!(stdout, "{shown} (No such file or directory)");
}

/// Kept-sources directory next to the output file
/// (`ToolsConfiguration.createOutputDirectory(…, "generated")`:
/// output parent, falling back to the target's parent).
pub(crate) fn generated_dir(request: &CompileRequest<'_>) -> std::path::PathBuf {
    let output = derived_output(request);
    match Path::new(&output).parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("generated"),
        _ => match Path::new(request.target).parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join("generated"),
            _ => std::path::PathBuf::from("generated"),
        },
    }
}

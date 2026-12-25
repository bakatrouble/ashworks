//! Port-only `--watch` mode for library builds (watch
//! ; contract in , "Watch
//! mode"). Same contract family as `mxmlc` watch, over the
//! shared `ash_driver::watch` polling engine: iteration 1
//! is a normal run, rebuilds print only what one compile prints
//! (the `Loading configuration file` lines print once, before
//! iteration 1), failed iterations keep watching, and
//! SIGINT/SIGTERM exits with the last compile's exit code.
//!
//! One iteration re-runs the whole post-config body the one-shot
//! driver runs — root resolution (include-classes/sources/
//! namespaces re-walked, so newly created sources join), icon and
//! resource-bundle checks, and `library::build` — because compc
//! staging has no separate per-compile stage to reuse. One-shot
//! validations (jobs value, required `output`, bad link-report
//! parent, unwritable output tmp) stay pre-loop, exactly as in
//! `run_parsed`; composition rejections likewise fire pre-compile.
//! `compc` has no `--project` or `-dump-config` variable (they
//! stay unknown-variable parse errors, as today); `--check` is
//! defined (port-only, as in `mxmlc`) and rejected in
//! combination with `--watch`, mirroring `mxmlc`,
//! and no multi-target mode (bare tokens keep today's ignored
//! behavior); structured diagnostics are rejected because the
//! one-shot capture renders a single document at process end.
//!
//! Watched set: the CLI `-source-path` directories `roots::resolve`
//! searches (default `"."`), the resolved root source files, and
//! the explicit file inputs the build reads — `-include-file`
//! sources, namespace manifest files, and `-include-libraries` /
//! config `library-path` SWC files — minus the outputs (archive
//! file or `-directory` tree, link/size-report files), the cache
//! dir tree, `.git`, and flexlib-internal source directories.
//! `-compiler.external-library-path` is parsed but never read by
//! the covered pipeline, so it is not watched. With
//! `--incremental-cache-dir` every rebuild goes through the
//! existing compc cache hook; without it, rebuilds are full.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_driver::structdiag::DiagnosticsFormat;
use ash_driver::watch::{WatchSpec, absolutize_lexical, run_watch};
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::{ReportedCode, ReportedSeverity};

use crate::compc::args::CompcInvocation;
use crate::compc::config::Config;
use crate::compc::help;
use crate::compc::{library, roots};
use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, collect_block};

/// Reference-shaped usage rejection (compc StartMessage shape):
/// banner on stdout, one `command line: Error:` line plus the
/// help suffix on stderr, exit 1.
pub(crate) fn reject(
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    message: &str,
    records: Option<&DiagnosticCollector>,
) -> ExitCode {
    let block = DiagnosticBlock::file_line("command line", ReportedSeverity::Error, message)
        .with_code(ReportedCode::Usage);
    let _ = write!(stdout, "{}", help::start_message());
    let _ = write!(stderr, "{}\n{}", block.render(), help::HELP_SUFFIX);
    collect_block(records, &block);
    ExitCode::from(1)
}

/// Composition rules for compc `--watch` (checked before any
/// config load; see the doc's composition table). The flags compc
/// does not define (`--project`, `-dump-config`) never reach here
/// — they are unknown-variable parse errors upstream, exactly as
/// in a non-watch run. `--check` is defined and rejected here,
/// mirroring `mxmlc`'s watch composition.
pub(crate) fn validate_watch_composition(
    args: &CompcInvocation,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: Option<&DiagnosticCollector>,
) -> Result<(), ExitCode> {
    if args.is_check_mode() {
        return Err(reject(
            stdout,
            stderr,
            "--watch may not be combined with --check",
            records,
        ));
    }
    let format = DiagnosticsFormat::from_flag(args.diagnostics_format.as_deref());
    if format.is_structured() {
        return Err(reject(
            stdout,
            stderr,
            "--watch may not be used with structured diagnostics (-diagnostics-format json/sarif)",
            records,
        ));
    }
    Ok(())
}

/// Compile once, then poll-and-rebuild until SIGINT/SIGTERM.
/// The resolved config is fixed for the process lifetime (the
/// one-shot `Loading` lines already printed); roots, checks and
/// the library build re-run per iteration.
pub(crate) fn run_watch_loop(
    args: &CompcInvocation,
    config: &Config,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    // Spec closure (watch): each baseline refresh
    // re-resolves roots, so root sources created mid-watch (e.g.
    // under an `-include-sources` tree outside the scanned
    // source-paths) join the watched files after the rebuild
    // that their sibling trigger caused.
    run_watch(
        || watch_spec(args, config),
        || compile_once(args, config, stdout, stderr),
    )
}

/// One watch iteration: the `run_parsed` tail (roots → checks →
/// build) with identical output and exit semantics per iteration.
fn compile_once(
    args: &CompcInvocation,
    config: &Config,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let resolved = match roots::resolve(args) {
        Ok(resolved) => resolved,
        Err(error) => return error.emit(stdout, stderr),
    };
    if let Err(error) = roots::check_icons(&resolved) {
        return error.emit(stdout, stderr);
    }
    if let Err(error) = roots::check_resource_bundles(args, &config.locales) {
        return error.emit(stdout, stderr);
    }
    match library::build_with_sink(
        args,
        config,
        &resolved,
        library::BuildSeams {
            sink: None,
            progress: None,
            records: None,
        },
        stdout,
        stderr,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = write!(stderr, "{}", error.render());
            ExitCode::from(1)
        }
    }
}

/// The watched set for this invocation (see module doc).
fn watch_spec(args: &CompcInvocation, config: &Config) -> WatchSpec {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (exclude_files, exclude_dirs) = exclusions(args);
    WatchSpec {
        dirs: watched_dirs(args, config, &cwd),
        files: watched_files(args, config),
        exclude_files,
        exclude_dirs,
    }
}

/// Source-path directories `roots::resolve` searches, minus
/// flexlib-internal trees (SDK inputs change via the SDK build).
fn watched_dirs(args: &CompcInvocation, config: &Config, cwd: &Path) -> Vec<PathBuf> {
    let flexlib_abs = absolutize_lexical(cwd, Path::new(&config.flexlib));
    let mut dirs: Vec<PathBuf> = Vec::new();
    for dir in roots::source_dirs(args) {
        if absolutize_lexical(cwd, &dir).starts_with(&flexlib_abs) {
            continue;
        }
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// Explicit file inputs: seeded root sources, `-include-file`
/// sources, namespace manifests, and library SWC files.
fn watched_files(args: &CompcInvocation, config: &Config) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    // Seed the root sources a first resolve finds (a failed resolve
    // seeds nothing; iteration 1 re-resolves and reports, and the
    // directory scan notices the file once it is created/fixed).
    if let Ok(resolved) = roots::resolve(args) {
        for root in &resolved.sources {
            push_unique(&mut files, root.path.clone());
        }
    }
    for pair in &args.include_files {
        if let Some((_, source)) = pair.split_once(',') {
            push_unique(&mut files, PathBuf::from(source.trim()));
        }
    }
    for pair in &args.namespaces {
        if let Some((_, manifest)) = pair.split_once(',') {
            push_unique(&mut files, PathBuf::from(manifest.trim()));
        }
    }
    for swc in args
        .include_libraries
        .iter()
        .chain(config.library_path.iter())
    {
        let path = PathBuf::from(swc);
        if path.is_file() {
            push_unique(&mut files, path);
        }
    }
    files
}

/// Compile outputs never recorded: the archive file (or the
/// `-directory` output tree), report placeholders, the cache dir.
fn exclusions(args: &CompcInvocation) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(output) = args.output.as_deref() {
        if args.directory {
            dirs.push(PathBuf::from(output));
        } else {
            files.push(PathBuf::from(output));
        }
    }
    if let Some(report) = &args.link_report {
        files.push(PathBuf::from(report));
    }
    if let Some(report) = &args.size_report {
        files.push(PathBuf::from(report));
    }
    if let Some(cache) = &args.incremental_cache_dir {
        dirs.push(PathBuf::from(cache));
    }
    (files, dirs)
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !path.as_os_str().is_empty() && !list.contains(&path) {
        list.push(path);
    }
}

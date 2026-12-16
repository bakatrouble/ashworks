//! Port-only `--watch` mode (slice 1 of the FLEX-4 watch/server gap;
//! see `docs/workflow/incremental.md`, "Watch mode").
//!
//! Contract: the first compile is exactly the non-watch run (same
//! stdout/stderr; the process exit code is only observable at the
//! end). The process then stays alive, polling the watched inputs,
//! and recompiles on change, printing each iteration's compile
//! output in the normal format. The `Loading configuration file`
//! lines and early validations print once, before iteration 1;
//! rebuilds print only what one compile prints. On SIGINT/SIGTERM
//! the loop exits with the *last compile's* exit code (a pending,
//! not-yet-started rebuild is abandoned). Parse/usage errors and
//! composition rejections behave exactly like non-watch errors
//! (StartMessage + `command line: Error:` + help suffix, exit 1)
//! and never enter the loop.
//!
//! Mechanism (std-only polling; no fsnotify in v1): every
//! [`POLL_INTERVAL`] the watched set is re-snapshotted as
//! path -> (length, FNV-1a content hash). A change triggers a
//! rebuild only after the snapshot repeats unchanged on the next
//! poll (debounce: partial writes and bursts coalesce into one
//! rebuild instead of torn compiles). Watched set: the target file
//! plus a recursive scan of every resolved source-path directory
//! (target's parent first, then CLI/config `-source-path` entries
//! via [`super::stage_roots::build_source_path`]), minus the
//! compile outputs (resolved `-output` SWF, `-link-report` file,
//! `--incremental-cache-dir` tree), `.git` directories, and
//! source-path directories inside the flexlib tree. Library/SWC
//! inputs outside those directories, config files, and theme
//! files outside them are documented v1 gaps.
//!
//! Signals: std has no signal API and the workspace forbids
//! `unsafe_code`, so registration goes through the safe
//! `signal-hook` flag API (justification in the workspace
//! `Cargo.toml`). Non-unix targets register nothing (default
//! disposition applies). With `--incremental-cache-dir` every
//! rebuild goes through the existing cache hook; without it,
//! rebuilds are full compiles.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use flex_compiler_core::structdiag::DiagnosticsFormat;
use flex_config::{FlexConfig, TokenContext};

use super::compile::{CompileRequest, compile_target, derived_output};
use super::config_args::mxmlc_args::MxmlcArgs;
use super::project::absolutize_lexical;

/// Poll interval between snapshot scans (short constant: tests
/// bound their waits by output, not sleeps; a 200ms cadence keeps
/// rebuild latency near-instant for a dev loop).
const POLL_INTERVAL: Duration = Duration::from_millis(200);

/// Content snapshot: path -> (byte length, FNV-1a content hash).
type Snapshot = BTreeMap<PathBuf, (u64, u64)>;

/// Reference-shaped usage rejection: StartMessage on stdout, one
/// `command line: Error:` line plus the help suffix on stderr,
/// exit 1. Shared with project mode (`--watch` + `--project`).
pub(crate) fn reject(
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    message: &str,
) -> ExitCode {
    let _ = write!(stdout, "{}", super::help::start_message());
    let _ = writeln!(stderr, "command line: Error: {message}");
    let _ = write!(stderr, "{}", super::help::HELP_SUFFIX);
    ExitCode::from(1)
}

/// Composition rules for `--watch` (checked before any config load
/// or compile; see the doc's composition table). `--project` is
/// rejected earlier, in project mode, because project handling
/// intercepts the invocation before the driver runs.
pub(crate) fn validate_watch_composition(
    parsed: &MxmlcArgs,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> Result<(), ExitCode> {
    let format = DiagnosticsFormat::from_flag(parsed.diagnostics.diagnostics_format.as_deref());
    let message = if parsed.is_check_mode() {
        Some("--watch may not be combined with --check")
    } else if parsed.output_extras.dump_config.is_some() {
        Some("--watch may not be combined with -dump-config")
    } else if !parsed.output_extras.target.is_empty() {
        Some("--watch may not be combined with --target")
    } else if parsed.file_specs.len() != 1 {
        Some("--watch requires exactly one file-spec")
    } else if format.is_structured() {
        Some("--watch may not be used with structured diagnostics (-diagnostics-format json/sarif)")
    } else {
        None
    };
    match message {
        Some(message) => Err(reject(stdout, stderr, message)),
        None => Ok(()),
    }
}

/// Compile once, then poll-and-rebuild until SIGINT/SIGTERM.
/// Config, flags and the watched-directory set are fixed for the
/// process lifetime (the config loaded by the driver is reused
/// every iteration); only source contents are re-read.
#[allow(
    clippy::too_many_arguments,
    reason = "mirrors the driver context bundle; grouping would churn the single call site"
)]
pub(crate) fn run_watch_loop(
    parsed: &MxmlcArgs,
    config: &FlexConfig,
    config_texts: &[String],
    config_paths: &[String],
    tokens: &TokenContext,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let target = parsed.file_specs.first().map_or("", String::as_str);
    let interrupted = Arc::new(AtomicBool::new(false));
    register_signals(&interrupted);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let request = make_request(target, config, tokens, parsed, config_texts, config_paths);
    let mut excl_files: HashSet<PathBuf> = HashSet::new();
    excl_files.insert(absolutize_lexical(
        &cwd,
        Path::new(&derived_output(&request)),
    ));
    if let Some(report) = &parsed.output_extras.link_report {
        excl_files.insert(absolutize_lexical(&cwd, report));
    }
    let mut excl_dirs: Vec<PathBuf> = Vec::new();
    if let Some(cache) = &parsed.compiler.incremental_cache_dir {
        excl_dirs.push(absolutize_lexical(&cwd, Path::new(cache)));
    }
    let dirs = watched_dirs(
        parsed,
        config,
        config_texts,
        config_paths,
        tokens,
        target,
        &cwd,
    );
    let mut last = compile_target(&request, stdout, stderr);
    let mut baseline = snapshot(&dirs, Path::new(target), &excl_files, &excl_dirs, &cwd);
    while !interrupted.load(Ordering::Relaxed) {
        if !sleep_poll(&interrupted) {
            break;
        }
        let candidate = snapshot(&dirs, Path::new(target), &excl_files, &excl_dirs, &cwd);
        if candidate == baseline {
            continue;
        }
        // Debounce: rebuild only once two consecutive snapshots
        // agree, so a half-written file settles before compiling.
        let mut stable = candidate;
        loop {
            if !sleep_poll(&interrupted) {
                return last;
            }
            let next = snapshot(&dirs, Path::new(target), &excl_files, &excl_dirs, &cwd);
            if next == stable {
                break;
            }
            stable = next;
        }
        last = compile_target(&request, stdout, stderr);
        // Baseline is the post-compile state: outputs are excluded
        // above, so files the compile itself wrote (kept generated
        // sources, cache entries outside the cache dir) do not
        // retrigger unless their content keeps changing.
        baseline = snapshot(&dirs, Path::new(target), &excl_files, &excl_dirs, &cwd);
    }
    last
}

fn make_request<'a>(
    target: &'a str,
    config: &'a FlexConfig,
    tokens: &'a TokenContext,
    parsed: &'a MxmlcArgs,
    config_texts: &'a [String],
    config_paths: &'a [String],
) -> CompileRequest<'a> {
    CompileRequest {
        target,
        config,
        tokens,
        args: parsed,
        config_texts,
        config_paths,
        link_report: parsed.output_extras.link_report.as_deref(),
        output_override: None,
        ignore_shared_output: false,
        shared: None,
    }
}

/// Resolved source-path directories for the target, minus
/// flexlib-internal directories (SDK trees are rebuilt by the SDK
/// build, not by editing them under this watcher; the target's own
/// parent is always kept, even inside a flexlib).
fn watched_dirs(
    parsed: &MxmlcArgs,
    config: &FlexConfig,
    config_texts: &[String],
    config_paths: &[String],
    tokens: &TokenContext,
    target: &str,
    cwd: &Path,
) -> Vec<PathBuf> {
    let pairs: Vec<(&str, Option<&str>)> = config_texts
        .iter()
        .zip(config_paths.iter())
        .map(|(text, path)| (text.as_str(), Some(path.as_str())))
        .collect();
    let extra = crate::staging::config::parse_extra_config_files(&pairs);
    let locales = config.compiler.locale.value.clone();
    let source_path =
        super::stage_roots::build_source_path(target, parsed, &extra, tokens, &locales);
    let flexlib_abs = absolutize_lexical(cwd, Path::new(&tokens.flexlib));
    let parent = Path::new(target).parent().unwrap_or_else(|| Path::new("."));
    let parent_abs = absolutize_lexical(cwd, parent);
    let mut dirs: Vec<PathBuf> = Vec::new();
    for dir in &source_path.directories {
        let path = PathBuf::from(dir);
        let abs = absolutize_lexical(cwd, &path);
        if abs != parent_abs && abs.starts_with(&flexlib_abs) {
            continue;
        }
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}

/// One hash pass over the tree: every regular file under `dirs`
/// (plus `target` itself), minus excluded files/dirs and `.git`.
/// Unreadable/vanishing files record as absent, which the
/// debounce pass absorbs.
fn snapshot(
    dirs: &[PathBuf],
    target: &Path,
    excl_files: &HashSet<PathBuf>,
    excl_dirs: &[PathBuf],
    cwd: &Path,
) -> Snapshot {
    let mut map = Snapshot::new();
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<PathBuf> = dirs.to_vec();
    while let Some(dir) = stack.pop() {
        let abs = absolutize_lexical(cwd, &dir);
        if excl_dirs.iter().any(|d| abs.starts_with(d)) {
            continue;
        }
        let key = std::fs::canonicalize(&dir).unwrap_or(abs);
        if !visited.insert(key) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                let is_git = path
                    .file_name()
                    .is_some_and(|name| name == std::ffi::OsStr::new(".git"));
                if !is_git {
                    stack.push(path);
                }
            } else if path.is_file() {
                record(&mut map, &path, excl_files, cwd);
            }
        }
    }
    record(&mut map, target, excl_files, cwd);
    map
}

fn record(map: &mut Snapshot, path: &Path, excl_files: &HashSet<PathBuf>, cwd: &Path) {
    if excl_files.contains(&absolutize_lexical(cwd, path)) {
        return;
    }
    if let Ok(bytes) = std::fs::read(path) {
        let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        map.insert(path.to_path_buf(), (len, content_hash(&bytes)));
    }
}

/// FNV-1a 64-bit over the file bytes (same stable hash family the
/// persistent cache uses; never the process-random std hasher).
fn content_hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Sleep one poll interval; `false` when interrupted meanwhile.
fn sleep_poll(interrupted: &AtomicBool) -> bool {
    std::thread::sleep(POLL_INTERVAL);
    !interrupted.load(Ordering::Relaxed)
}

/// SIGINT/SIGTERM -> flag. Registration failure leaves the default
/// disposition in place (the process then dies by the signal
/// instead of exiting with the last compile's code).
#[cfg(unix)]
fn register_signals(flag: &Arc<AtomicBool>) {
    let _ = signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(flag));
    let _ = signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(flag));
}

#[cfg(not(unix))]
fn register_signals(_flag: &Arc<AtomicBool>) {}

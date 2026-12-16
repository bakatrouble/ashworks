//! Shared polling engine for the CLIs' port-only `--watch` modes
//! (`mxmlc-cli` slice 1, `compc-cli` slice 2; contract in
//! `docs/workflow/incremental.md`, "Watch mode").
//!
//! The engine is deliberately CLI-agnostic: each consumer supplies
//! a [`WatchSpec`] (directories to scan recursively, explicit
//! files, excluded outputs) and a compile closure, and this module
//! owns the semantics both share — 200 ms polling, FNV-1a
//! content-hash snapshots (never mtime-only, so a touch is not a
//! change), a two-equal-snapshot debounce (partial writes and
//! bursts coalesce into one settled rebuild), SIGINT/SIGTERM
//! handling, and the last-compile exit-code rule. Watching is
//! std-only polling in v1 (no fsnotify); signal registration goes
//! through the safe `signal-hook` flag API because std has no
//! signal API and the workspace forbids `unsafe_code`.

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Poll interval between snapshot scans (short constant: rebuild
/// latency stays dev-loop-instant; tests bound waits by output).
const POLL_INTERVAL: Duration = Duration::from_millis(200);

/// Content snapshot: path -> (byte length, FNV-1a content hash).
type Snapshot = BTreeMap<PathBuf, (u64, u64)>;

/// What to watch: directories scanned recursively, explicit files
/// recorded individually (target sources, SWC/manifest inputs),
/// and outputs excluded from both. Paths may be relative; they
/// resolve against the process working directory at `run_watch`
/// entry and stay fixed for the watch lifetime.
#[derive(Debug, Clone, Default)]
pub struct WatchSpec {
    /// Directories scanned recursively (`.git` subtrees skipped).
    pub dirs: Vec<PathBuf>,
    /// Explicit files recorded on every snapshot.
    pub files: Vec<PathBuf>,
    /// Exact files never recorded (the compile's own outputs).
    pub exclude_files: Vec<PathBuf>,
    /// Directory trees never descended (outputs, cache dirs).
    pub exclude_dirs: Vec<PathBuf>,
}

/// Lexically absolutize `path` against `base` and normalize `.`/`..`
/// components without touching the filesystem.
#[must_use]
pub fn absolutize_lexical(base: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::RootDir => out.push(Component::RootDir),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
        }
    }
    out
}

/// Run `compile` once, then poll-and-rebuild until SIGINT/SIGTERM
/// (unix; other targets register nothing). Returns the **last
/// compile's** exit code; a rebuild still in its debounce window
/// when the signal lands is abandoned. A failed compile never
/// ends the loop — the caller decides what one iteration prints.
pub fn run_watch<F>(spec: &WatchSpec, mut compile: F) -> ExitCode
where
    F: FnMut() -> ExitCode,
{
    let interrupted = Arc::new(AtomicBool::new(false));
    register_signals(&interrupted);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let excl_files: HashSet<PathBuf> = spec
        .exclude_files
        .iter()
        .map(|p| absolutize_lexical(&cwd, p))
        .collect();
    let excl_dirs: Vec<PathBuf> = spec
        .exclude_dirs
        .iter()
        .map(|p| absolutize_lexical(&cwd, p))
        .collect();
    let snap = |spec: &WatchSpec| snapshot(spec, &excl_files, &excl_dirs, &cwd);
    let mut last = compile();
    let mut baseline = snap(spec);
    while !interrupted.load(Ordering::Relaxed) {
        if !sleep_poll(&interrupted) {
            break;
        }
        let candidate = snap(spec);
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
            let next = snap(spec);
            if next == stable {
                break;
            }
            stable = next;
        }
        last = compile();
        // Baseline is the post-compile state: excluded outputs do
        // not retrigger, and files the compile itself wrote inside
        // the tree join the baseline (stable content stays quiet).
        baseline = snap(spec);
    }
    last
}

/// One hash pass: every regular file under `spec.dirs` (recursive,
/// `.git` skipped, symlink cycles cut by canonicalized visited
/// dirs) plus every `spec.files` entry, minus exclusions.
/// Unreadable/vanishing files record as absent, which the
/// debounce pass absorbs.
fn snapshot(
    spec: &WatchSpec,
    excl_files: &HashSet<PathBuf>,
    excl_dirs: &[PathBuf],
    cwd: &Path,
) -> Snapshot {
    let mut map = Snapshot::new();
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<PathBuf> = spec.dirs.clone();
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
    for file in &spec.files {
        record(&mut map, file, excl_files, cwd);
    }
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

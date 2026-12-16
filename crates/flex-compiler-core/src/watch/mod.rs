//! Shared polling engine for the CLIs' port-only `--watch` modes
//! (`mxmlc-cli` slice 1, `compc-cli` slice 2; contract in
//! `docs/workflow/incremental.md`, "Watch mode").
//!
//! The engine is deliberately CLI-agnostic: each consumer supplies
//! a spec closure (recomputing its [`WatchSpec`] — directories to
//! scan recursively, explicit files, excluded outputs) and a
//! compile closure, and this module owns the semantics both share
//! — event-or-poll wakeups (see below), FNV-1a content-hash
//! snapshots (never mtime-only, so a touch is not a change), a
//! two-equal-snapshot debounce with a minimum settle spacing
//! (partial writes and bursts coalesce into one settled
//! rebuild), SIGINT/SIGTERM handling, and the last-compile
//! exit-code rule. Wakeups come from a native filesystem
//! notification waiter on unix by default (`watch::native`,
//! `notify`/inotify; every wakeup still verified by full
//! snapshot compare), falling back to std-only 200 ms polling on
//! init failure, under `FLEX_WATCH_NATIVE=0`, and on non-unix.
//! Signal registration goes through the safe `signal-hook` flag
//! API because std has no signal API and the workspace forbids
//! `unsafe_code`.
//!
//! Spec refresh (watch slice 4): the spec closure is re-evaluated
//! only at baseline points — once at entry and once after each
//! compile — never inside a debounce window, so snapshot
//! comparisons never cross spec generations. Paths a refreshed
//! spec adds join the new baseline; paths it drops stop being
//! recorded. Recheck rule (slice 6): if the adopted baseline
//! differs from the settled snapshot the last compile consumed
//! (edits landed during the compile/adoption window, or the
//! refreshed spec grew), the baseline is settle-checked and
//! rebuilt once more — at most one extra rebuild, then stable
//! (next adoption compares equal). Without it, an edit landing
//! mid-adoption would be silently absorbed into the baseline
//! and never rebuild. Deleting a watched directory without any
//! spec-input change still fires one rebuild (its files vanish
//! from the candidate), after which the refreshed spec drops it.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[cfg(unix)]
mod native;
mod snapshot;

use snapshot::snapshot;

/// Poll interval between snapshot scans (short constant: rebuild
/// latency stays dev-loop-instant; tests bound waits by output).
const POLL_INTERVAL: Duration = Duration::from_millis(200);

/// What to watch: directories scanned recursively, explicit files
/// recorded individually (target sources, SWC/manifest inputs),
/// and outputs excluded from both. Paths may be relative; they
/// resolve against the process working directory. A spec is one
/// generation: `run_watch` re-evaluates the consumer's spec
/// closure at entry and after each compile (see module doc).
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
///
/// `spec_fn` is re-evaluated at entry and after each compile
/// (baseline adoption; see the module doc for the invariants).
/// It is never called during a debounce window.
pub fn run_watch<F, S>(mut spec_fn: S, mut compile: F) -> ExitCode
where
    F: FnMut() -> ExitCode,
    S: FnMut() -> WatchSpec,
{
    let interrupted = Arc::new(AtomicBool::new(false));
    register_signals(&interrupted);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut spec = spec_fn();
    let (mut excl_files, mut excl_dirs) = exclusions(&spec, &cwd);
    let mut waiter: Box<dyn Waiter> = make_waiter(&spec, &excl_files, &excl_dirs, &cwd);
    // Settled snapshot the next compile will consume (entry:
    // pre-compile snapshot; later: the debounce winner). The
    // post-compile baseline is compared against it below.
    let mut pre = snapshot(&spec, &excl_files, &excl_dirs, &cwd);
    let mut last = compile();
    let mut baseline = snapshot(&spec, &excl_files, &excl_dirs, &cwd);
    while !interrupted.load(Ordering::Relaxed) {
        // Recheck path: the baseline differs from what the last
        // compile consumed — edits landed during the compile or
        // its adoption window, or the refreshed spec grew. Those
        // edits must not be silently absorbed into the baseline:
        // settle-check the baseline and rebuild once more (the
        // bounded at-most-one-extra adoption rebuild).
        let mut stable = if baseline == pre {
            if !waiter.wait(&interrupted, waiter.main_interval()) {
                break;
            }
            let candidate = snapshot(&spec, &excl_files, &excl_dirs, &cwd);
            if candidate == baseline {
                continue;
            }
            candidate
        } else {
            baseline.clone()
        };
        // Debounce: rebuild only once two consecutive snapshots
        // agree, so a half-written file settles before compiling.
        // The spec generation is frozen for the whole window, and
        // settle snapshots are at least POLL_INTERVAL apart even
        // when a native waiter wakes early on events — otherwise
        // two snapshots squeezed between burst writes (or inside
        // one torn write) could "agree" prematurely (slice 5).
        let mut stable_at = Instant::now();
        loop {
            let remaining = POLL_INTERVAL.saturating_sub(stable_at.elapsed());
            if !remaining.is_zero() && !waiter.wait(&interrupted, remaining) {
                return last;
            }
            if interrupted.load(Ordering::Relaxed) {
                return last;
            }
            if !remaining.is_zero() {
                continue;
            }
            let next = snapshot(&spec, &excl_files, &excl_dirs, &cwd);
            if next == stable {
                break;
            }
            stable = next;
            stable_at = Instant::now();
        }
        pre = stable;
        last = compile();
        // Baseline adoption: refresh the spec, then snapshot the
        // post-compile state under it. Excluded outputs do not
        // retrigger; files the compile itself wrote inside the
        // tree join the baseline. If that baseline differs from
        // the settled snapshot this compile consumed (`pre`),
        // the loop head settle-checks and rebuilds once more
        // instead of absorbing the difference silently.
        spec = spec_fn();
        (excl_files, excl_dirs) = exclusions(&spec, &cwd);
        // Baseline BEFORE reconfigure: an edit landing during
        // watcher re-registration must not join the baseline
        // silently (it would never rebuild). Snapshot first
        // (the polling-equivalent window), then re-register;
        // events queued meanwhile wake the next comparison.
        baseline = snapshot(&spec, &excl_files, &excl_dirs, &cwd);
        waiter.reconfigure(&spec, &excl_files, &excl_dirs, &cwd);
    }
    last
}

/// Absolutized exclusion sets for one spec generation.
fn exclusions(spec: &WatchSpec, cwd: &Path) -> (HashSet<PathBuf>, Vec<PathBuf>) {
    let files: HashSet<PathBuf> = spec
        .exclude_files
        .iter()
        .map(|p| absolutize_lexical(cwd, p))
        .collect();
    let dirs: Vec<PathBuf> = spec
        .exclude_dirs
        .iter()
        .map(|p| absolutize_lexical(cwd, p))
        .collect();
    (files, dirs)
}

/// Wake-source for the poll loop: decides when the next snapshot
/// happens. Every wakeup is verified by a full content-hash
/// snapshot in the engine loop, so backends only affect latency
/// and idle cost, never rebuild correctness.
trait Waiter {
    /// Idle wakeup cadence (native safety net vs polling cadence).
    fn main_interval(&self) -> Duration;
    /// Block until an event, the `max` bound, or interruption;
    /// `false` when interrupted meanwhile.
    fn wait(&mut self, interrupted: &AtomicBool, max: Duration) -> bool;
    /// Adopt a refreshed spec generation (re-register watches).
    fn reconfigure(
        &mut self,
        spec: &WatchSpec,
        excl_files: &HashSet<PathBuf>,
        excl_dirs: &[PathBuf],
        cwd: &Path,
    );
}

/// Std-only polling waiter (the fallback on every platform).
struct PollingWaiter;

impl Waiter for PollingWaiter {
    fn main_interval(&self) -> Duration {
        POLL_INTERVAL
    }

    fn wait(&mut self, interrupted: &AtomicBool, max: Duration) -> bool {
        sleep_sliced(max, interrupted)
    }

    fn reconfigure(
        &mut self,
        _spec: &WatchSpec,
        _excl_files: &HashSet<PathBuf>,
        _excl_dirs: &[PathBuf],
        _cwd: &Path,
    ) {
    }
}

/// Pick the waiter for this run: native when enabled and its
/// registration succeeds, polling otherwise (always on non-unix).
#[cfg(unix)]
fn make_waiter(
    spec: &WatchSpec,
    excl_files: &HashSet<PathBuf>,
    excl_dirs: &[PathBuf],
    cwd: &Path,
) -> Box<dyn Waiter> {
    if native::enabled()
        && let Some(waiter) = native::NativeWaiter::new(spec, excl_files, excl_dirs, cwd)
    {
        return Box::new(waiter);
    }
    Box::new(PollingWaiter)
}

#[cfg(not(unix))]
fn make_waiter(
    _spec: &WatchSpec,
    _excl_files: &HashSet<PathBuf>,
    _excl_dirs: &[PathBuf],
    _cwd: &Path,
) -> Box<dyn Waiter> {
    Box::new(PollingWaiter)
}

/// Sleep up to `max` in slices, checking the interrupt flag;
/// `false` when interrupted meanwhile.
pub(super) fn sleep_sliced(max: Duration, interrupted: &AtomicBool) -> bool {
    let deadline = Instant::now() + max;
    loop {
        if interrupted.load(Ordering::Relaxed) {
            return false;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return !interrupted.load(Ordering::Relaxed);
        }
        std::thread::sleep(remaining.min(Duration::from_millis(25)));
    }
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

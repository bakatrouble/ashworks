//! Native filesystem-notification waiter (unix only): wakes the
//! engine on relevant events instead of polling, with a periodic
//! safety snapshot wakeup so missed/overflowed events degrade to
//! bounded-latency polling rather than staleness. Every wakeup is
//! still verified by the engine's full content-hash snapshot
//! compare (see `super`), so event semantics never decide a
//! rebuild — they only decide when to look.
//!
//! Registration is per spec generation (re-registered at each
//! baseline refresh, backlog drained): recursive watches on
//! `spec.dirs`, plain parent-dir watches for explicit
//! `spec.files`. Any registration failure on an existing path, or
//! a dead channel, disables native mode for the run and the
//! waiter falls back to sliced sleeps (polling cadence).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher as _};

use super::{WatchSpec, absolutize_lexical, sleep_sliced};
use std::sync::mpsc::Sender;
use std::sync::mpsc::channel;

/// Safety cadence: wake for a verification snapshot at least this
/// often even with no events (missed-event bound).
const SAFETY_INTERVAL: Duration = Duration::from_millis(2000);

/// Default when `FLEX_WATCH_NATIVE` is unset: native on unix
/// (measurements: ~3x lower idle CPU on a 20k-file tree,
/// latency parity, burst-correct; polling remains the fallback
/// on init failure and via `FLEX_WATCH_NATIVE=0`).
const DEFAULT_NATIVE: bool = true;

/// Whether native notifications are requested: `FLEX_WATCH_NATIVE=1`
/// enables, `=0` forces polling, unset follows `DEFAULT_NATIVE`.
pub(super) fn enabled() -> bool {
    match std::env::var("FLEX_WATCH_NATIVE").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ => DEFAULT_NATIVE,
    }
}

pub(super) struct NativeWaiter {
    rx: Receiver<Result<Event, notify::Error>>,
    tx: Sender<Result<Event, notify::Error>>,
    watcher: Option<RecommendedWatcher>,
    excl_files: HashSet<PathBuf>,
    excl_dirs: Vec<PathBuf>,
    cwd: PathBuf,
    disabled: bool,
}

impl NativeWaiter {
    /// Create the watcher and register the entry generation.
    /// `None` when the OS watcher cannot be created or an existing
    /// watched path refuses registration (caller falls back).
    pub(super) fn new(
        spec: &WatchSpec,
        excl_files: &HashSet<PathBuf>,
        excl_dirs: &[PathBuf],
        cwd: &Path,
    ) -> Option<Self> {
        let (tx, rx) = channel();
        let mut waiter = NativeWaiter {
            rx,
            tx,
            watcher: None,
            excl_files: excl_files.clone(),
            excl_dirs: excl_dirs.to_vec(),
            cwd: cwd.to_path_buf(),
            disabled: false,
        };
        if waiter.register(spec) {
            Some(waiter)
        } else {
            None
        }
    }

    /// Fresh registration for one spec generation. Missing paths
    /// are skipped (the safety snapshot notices their creation);
    /// a failure on an existing path disables native mode.
    fn register(&mut self, spec: &WatchSpec) -> bool {
        let Ok(watcher) = notify::recommended_watcher(self.tx.clone()) else {
            self.disabled = true;
            return false;
        };
        let mut watcher = watcher;
        for dir in &spec.dirs {
            if dir.is_dir() && watcher.watch(dir, RecursiveMode::Recursive).is_err() {
                self.disabled = true;
                return false;
            }
        }
        let mut parents: Vec<PathBuf> = Vec::new();
        for file in &spec.files {
            let parent = file
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
            if parent.is_dir() && !parents.contains(&parent) {
                parents.push(parent);
            }
        }
        for parent in parents {
            if watcher.watch(&parent, RecursiveMode::NonRecursive).is_err() {
                self.disabled = true;
                return false;
            }
        }
        self.watcher = Some(watcher);
        // No backlog drain here: events are wakeup hints only
        // (the engine verifies by snapshot), and draining after
        // registration would discard edits that land between
        // re-registration and the baseline snapshot — they would
        // join the baseline silently and never rebuild (// race found by the compc broken-edit test under load).
        // Stale-generation events merely cost one verify pass.
        true
    }

    fn drain(&self) {
        while self.rx.try_recv().is_ok() {}
    }

    /// Whether any event path survives the generation's exclusions
    /// (outputs/cache trees/`.git` never wake a snapshot).
    /// Access/metadata-only events never wake either: notify's
    /// inotify mask includes OPEN, so our own snapshot reads would
    /// otherwise self-trigger an unbounded wake loop (measured
    /// at over 150% of a core). Content changes always also
    /// produce
    /// Modify/Data, Create, Remove, or Rename events; anything
    /// filtered anyway is caught by the safety snapshot.
    fn relevant(&self, event: &Event) -> bool {
        use notify::EventKind;
        if matches!(
            event.kind,
            EventKind::Access(_) | EventKind::Modify(notify::event::ModifyKind::Metadata(_))
        ) {
            return false;
        }
        event.paths.iter().any(|path| {
            if path
                .components()
                .any(|c| c.as_os_str() == std::ffi::OsStr::new(".git"))
            {
                return false;
            }
            let abs = absolutize_lexical(&self.cwd, path);
            !self.excl_files.contains(&abs) && !self.excl_dirs.iter().any(|d| abs.starts_with(d))
        })
    }
}

impl super::Waiter for NativeWaiter {
    fn main_interval(&self) -> Duration {
        if self.disabled {
            super::POLL_INTERVAL
        } else {
            SAFETY_INTERVAL
        }
    }

    fn wait(&mut self, interrupted: &AtomicBool, max: Duration) -> bool {
        if self.disabled {
            return sleep_sliced(max, interrupted);
        }
        let deadline = Instant::now() + max;
        loop {
            if interrupted.load(Ordering::Relaxed) {
                return false;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return !interrupted.load(Ordering::Relaxed);
            }
            let window = remaining.min(Duration::from_millis(25));
            match self.rx.recv_timeout(window) {
                Ok(Ok(event)) => {
                    if self.relevant(&event) {
                        self.drain();
                        return !interrupted.load(Ordering::Relaxed);
                    }
                }
                Ok(Err(_)) => {
                    // Overflow/transport error: wake and let the
                    // full snapshot verify (bounded staleness).
                    self.drain();
                    return !interrupted.load(Ordering::Relaxed);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.disabled = true;
                    return sleep_sliced(max, interrupted);
                }
            }
        }
    }

    fn reconfigure(
        &mut self,
        spec: &WatchSpec,
        excl_files: &HashSet<PathBuf>,
        excl_dirs: &[PathBuf],
        cwd: &Path,
    ) {
        self.excl_files.clone_from(excl_files);
        self.excl_dirs.clear();
        self.excl_dirs.extend_from_slice(excl_dirs);
        self.cwd = cwd.to_path_buf();
        if !self.disabled {
            // Fresh watcher per generation; register() assigns
            // over the old one, so watches overlap during the
            // swap instead of leaving a gap (events duplicated
            // into the shared channel are harmless hints).
            self.register(spec);
        }
    }
}

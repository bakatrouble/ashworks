//! Build-progress display for `ashworks build`
//! (and the other typed compile subcommands):
//! `ash-driver` reports through
//! [`ash_compiler::BuildProgressSink`] (atomic
//! increments at stage completions — no locks on
//! the hot path); this module polls that state
//! from a ticker thread and renders one indicatif
//! bar on stderr. The ticker owns all drawing;
//! workers never touch a lock or a writer.
//!
//! The display is on only when stderr is a TTY
//! and the environment is interactive (no `CI`,
//! no `NO_COLOR`, no dumb terminal): piped,
//! redirected, CI, and test-harness runs never
//! attach a sink at all, so their stdout/stderr
//! stay byte-identical to a no-progress build.

use std::io::IsTerminal as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::Duration;

use ash_compiler::{BuildPhase, BuildProgressSink, ProgressSink};

/// Ticker poll interval.
const POLL: Duration = Duration::from_millis(120);

/// Shared progress state: atomics written by the
/// compile (any thread), read by the ticker.
#[derive(Debug)]
pub struct BuildProgressState {
    phase: AtomicU8,
    units_total: AtomicUsize,
    units_done: AtomicUsize,
}

impl Default for BuildProgressState {
    fn default() -> Self {
        Self {
            // Code 0 is `Discovering` (see `BuildPhase::code`).
            phase: AtomicU8::new(0),
            units_total: AtomicUsize::new(0),
            units_done: AtomicUsize::new(0),
        }
    }
}

impl BuildProgressState {
    /// Fresh state (phase `Discovering`, no counts).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Current phase.
    #[must_use]
    pub fn current_phase(&self) -> BuildPhase {
        BuildPhase::from_code(self.phase.load(Ordering::Relaxed))
    }

    /// `(generated, total)` unit counters.
    #[must_use]
    pub fn units(&self) -> (usize, usize) {
        (
            self.units_done.load(Ordering::Relaxed),
            self.units_total.load(Ordering::Relaxed),
        )
    }
}

impl BuildProgressSink for BuildProgressState {
    fn phase(&self, phase: BuildPhase) {
        self.phase.store(phase.code(), Ordering::Relaxed);
    }

    fn units_total(&self, total: usize) {
        self.units_total.store(total, Ordering::Relaxed);
    }

    fn unit_generated(&self) {
        self.units_done.fetch_add(1, Ordering::Relaxed);
    }
}

/// Blocker bit: `CI` present in the environment.
pub const BLOCK_CI: u8 = 1;
/// Blocker bit: `NO_COLOR` present in the environment.
pub const BLOCK_NO_COLOR: u8 = 2;
/// Blocker bit: `TERM=dumb`.
pub const BLOCK_TERM_DUMB: u8 = 4;

/// Whether the progress display may run: a TTY
/// stderr in an interactive environment (no
/// blocker bits set). Pure for tests;
/// [`progress_enabled`] feeds it the process
/// state.
#[must_use]
pub const fn resolve_enabled(stderr_is_tty: bool, blockers: u8) -> bool {
    stderr_is_tty && blockers == 0
}

/// [`resolve_enabled`] against the process
/// environment: `CI` present (any value),
/// `NO_COLOR` present (any value, per the
/// no-color.org convention, matching the CLI
/// kit's color gate), or `TERM=dumb` disables;
/// otherwise the real stderr's terminal state
/// decides.
#[must_use]
pub fn progress_enabled() -> bool {
    let mut blockers = 0_u8;
    if std::env::var_os("CI").is_some() {
        blockers |= BLOCK_CI;
    }
    if std::env::var_os("NO_COLOR").is_some() {
        blockers |= BLOCK_NO_COLOR;
    }
    if std::env::var("TERM").is_ok_and(|term| term == "dumb") {
        blockers |= BLOCK_TERM_DUMB;
    }
    resolve_enabled(std::io::stderr().is_terminal(), blockers)
}

/// One compile's progress display: shared state
/// plus the resolved on/off decision. When off,
/// [`Self::sink`] is `None` (the library reports
/// nothing) and [`Self::run`] is a plain call —
/// the compile's streams are untouched.
pub struct ProgressDisplay {
    state: Arc<BuildProgressState>,
    enabled: bool,
}

impl Default for ProgressDisplay {
    fn default() -> Self {
        Self::new()
    }
}

impl ProgressDisplay {
    /// Display resolved from the process state
    /// ([`progress_enabled`]).
    #[must_use]
    pub fn new() -> Self {
        Self::with_enabled(progress_enabled())
    }

    /// Display with an explicit on/off decision
    /// (tests).
    #[must_use]
    pub fn with_enabled(enabled: bool) -> Self {
        Self {
            state: Arc::new(BuildProgressState::new()),
            enabled,
        }
    }

    /// Whether the ticker will render.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// The shared state (the sink when enabled).
    #[must_use]
    pub fn state(&self) -> &BuildProgressState {
        &self.state
    }

    /// Sink to attach to the compile request:
    /// the shared state when enabled, empty
    /// otherwise (no reporting overhead at all).
    #[must_use]
    pub fn sink(&self) -> ProgressSink {
        if self.enabled {
            ProgressSink::new(Arc::clone(&self.state) as Arc<dyn BuildProgressSink>)
        } else {
            ProgressSink::default()
        }
    }

    /// Run `work` with the ticker rendering
    /// `state` (a plain call when disabled).
    /// Records the `Done` mark and joins the
    /// ticker — which clears its bar — before
    /// returning `work`'s result, so diagnostics
    /// emitted afterwards never interleave with
    /// the bar.
    pub fn run<F: FnOnce() -> R, R>(&self, work: F) -> R {
        if !self.enabled {
            return work();
        }
        let ticker_state = Arc::clone(&self.state);
        std::thread::scope(|scope| {
            let ticker = scope.spawn(move || ticker_rich(&ticker_state));
            let result = work();
            self.state.phase(BuildPhase::Done);
            let _ = ticker.join();
            result
        })
    }
}

/// Rich ticker: one bar on stderr that shows a
/// spinner with the current phase label, switching
/// to a counted bar (with ETA) for the codegen
/// phase while its unit total is known. The
/// ticker thread owns the bar; it only reads the
/// shared atomics.
fn ticker_rich(state: &BuildProgressState) {
    use indicatif::{ProgressBar, ProgressStyle};

    let spinner_style = ProgressStyle::with_template("{spinner} {msg}")
        .unwrap_or_else(|_| ProgressStyle::default_spinner());
    let bar_style = ProgressStyle::with_template("{msg} {bar:28.cyan/blue} {pos}/{len} eta {eta}")
        .unwrap_or_else(|_| ProgressStyle::default_bar());
    let bar = ProgressBar::new_spinner();
    bar.set_style(spinner_style.clone());
    let mut counted = false;
    loop {
        let phase = state.current_phase();
        let (done, total) = state.units();
        let want_counted = phase == BuildPhase::Codegen && total > 0;
        if want_counted != counted {
            counted = want_counted;
            if counted {
                bar.set_style(bar_style.clone());
            } else {
                bar.set_style(spinner_style.clone());
            }
        }
        if counted {
            bar.set_length(u64::try_from(total).unwrap_or(0));
            bar.set_position(u64::try_from(done.min(total)).unwrap_or(0));
            bar.set_message(phase.label().to_string());
        } else {
            bar.set_message(phase.label().to_string());
            bar.tick();
        }
        if phase == BuildPhase::Done {
            break;
        }
        std::thread::sleep(POLL);
    }
    bar.finish_and_clear();
}

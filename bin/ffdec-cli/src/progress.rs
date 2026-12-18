// SPDX-License-Identifier: LGPL-3.0-or-later
//! Progress display for `ffdec decompile`
//! (FLEX-270): `ffdec-lib` reports through
//! [`XflProgressSink`] (atomic increments on
//! pool workers — no locks on the hot path);
//! this module polls that state from a ticker
//! thread and renders either indicatif bars
//! (TTY) or throttled plain lines (piped with
//! `--progress`). The ticker owns all drawing;
//! workers never touch a lock or a writer.
//!
//! Plain lines go to the process stderr (the
//! ticker thread cannot borrow the caller's
//! writer); the final stdout line is unchanged.

use std::io::{IsTerminal, Write as _};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ffdec_lib::flash::xfl::progress::{XflPhase, XflProgressSink};

/// Ticker poll interval.
const POLL: Duration = Duration::from_millis(120);

/// One phase-transition mark (wall + process CPU).
#[derive(Debug, Clone)]
struct PhaseMark {
    phase: XflPhase,
    at: Instant,
    cpu_secs: f64,
}

/// Shared progress state: atomics written by the
/// converter (any thread), read by the ticker.
#[derive(Debug)]
pub struct ProgressState {
    phase: AtomicU8,
    symbols_done: AtomicUsize,
    symbols_total: AtomicUsize,
    marks: Mutex<Vec<PhaseMark>>,
}

impl Default for ProgressState {
    fn default() -> Self {
        Self {
            // Code 0 is `Load` (see `XflPhase::code`).
            phase: AtomicU8::new(0),
            symbols_done: AtomicUsize::new(0),
            symbols_total: AtomicUsize::new(0),
            marks: Mutex::new(Vec::new()),
        }
    }
}

impl ProgressState {
    /// Fresh state (phase `Load`, no marks).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Current phase.
    #[must_use]
    pub fn current_phase(&self) -> XflPhase {
        XflPhase::from_code(self.phase.load(Ordering::Relaxed))
    }

    /// `(done, total)` symbol-conversion counters.
    #[must_use]
    pub fn symbols(&self) -> (usize, usize) {
        (
            self.symbols_done.load(Ordering::Relaxed),
            self.symbols_total.load(Ordering::Relaxed),
        )
    }
}

impl XflProgressSink for ProgressState {
    fn phase(&self, phase: XflPhase) {
        self.phase.store(phase.code(), Ordering::Relaxed);
        if let Ok(mut marks) = self.marks.lock() {
            marks.push(PhaseMark {
                phase,
                at: Instant::now(),
                cpu_secs: cpu_seconds(),
            });
        }
    }

    fn symbols_total(&self, total: usize) {
        self.symbols_total.store(total, Ordering::Relaxed);
    }

    fn symbol_completed(&self) {
        self.symbols_done.fetch_add(1, Ordering::Relaxed);
    }
}

/// Process CPU seconds (user+system) from
/// `/proc/self/stat`; `0.0` where unavailable
/// (profiling marks only — USER_HZ is 100 on
/// Linux, the only target for stage timing).
fn cpu_seconds() -> f64 {
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else {
        return 0.0;
    };
    let Some(close) = stat.rfind(')') else {
        return 0.0;
    };
    let fields: Vec<&str> = stat[close + 2..].split_whitespace().collect();
    // Post-comm tokens start at field 3 (state):
    // utime (14) is index 11, stime (15) index 12.
    let ticks = |index: usize| -> f64 {
        fields
            .get(index)
            .and_then(|text| text.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    (ticks(11) + ticks(12)) / 100.0
}

/// Display mode for one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// No display (piped without `--progress`).
    Off,
    /// Throttled plain stderr lines.
    Plain,
    /// indicatif MultiProgress bars (TTY).
    Rich,
}

/// Resolve the display mode: rich bars on a TTY
/// (stderr), plain lines when `--progress` (or
/// `FFDEC_PROFILE`) is set without a TTY, silent
/// when piped without `--progress`.
#[must_use]
pub fn resolve_mode(requested: bool, profile: bool) -> Mode {
    if std::io::stderr().is_terminal() {
        Mode::Rich
    } else if requested || profile {
        Mode::Plain
    } else {
        Mode::Off
    }
}

/// Whether `FFDEC_PROFILE` is set (stage timing
/// table on stderr at the end of the run).
#[must_use]
pub fn profile_requested() -> bool {
    std::env::var_os("FFDEC_PROFILE").is_some()
}

/// Runs `work` with the ticker thread rendering
/// `state` (no ticker in `Off` mode). Records the
/// `Done` mark and joins the ticker before
/// returning `work`'s result.
pub fn run_tracked<F: FnOnce() -> R, R>(
    state: &std::sync::Arc<ProgressState>,
    mode: Mode,
    work: F,
) -> R {
    if mode == Mode::Off {
        return work();
    }
    let ticker_state = state.clone();
    std::thread::scope(|scope| {
        let ticker = scope.spawn(move || match mode {
            Mode::Plain => ticker_plain(&ticker_state),
            Mode::Rich => ticker_rich(&ticker_state),
            Mode::Off => {}
        });
        let result = work();
        state.phase(XflPhase::Done);
        let _ = ticker.join();
        result
    })
}

/// Per-phase timing lines aggregated over the
/// marks in `state` (`ffdec-profile: <phase>
/// wall=… cpu=…` plus a total), for
/// `FFDEC_PROFILE` runs.
#[must_use]
pub fn timing_lines(state: &ProgressState) -> Vec<String> {
    let Ok(marks) = state.marks.lock() else {
        return Vec::new();
    };
    let mut order: Vec<XflPhase> = Vec::new();
    let mut totals: Vec<(f64, f64)> = Vec::new();
    for pair in marks.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        let wall = to.at.duration_since(from.at).as_secs_f64();
        let cpu = (to.cpu_secs - from.cpu_secs).max(0.0);
        if let Some(index) = order.iter().position(|phase| *phase == from.phase) {
            totals[index].0 += wall;
            totals[index].1 += cpu;
        } else {
            order.push(from.phase);
            totals.push((wall, cpu));
        }
    }
    let mut lines: Vec<String> = order
        .iter()
        .zip(&totals)
        .map(|(phase, (wall, cpu))| {
            format!(
                "ffdec-profile: {} wall={wall:.3}s cpu={cpu:.3}s",
                phase.label()
            )
        })
        .collect();
    if let (Some(first), Some(last)) = (marks.first(), marks.last()) {
        let wall = last.at.duration_since(first.at).as_secs_f64();
        let cpu = (last.cpu_secs - first.cpu_secs).max(0.0);
        lines.push(format!(
            "ffdec-profile: total wall={wall:.3}s cpu={cpu:.3}s"
        ));
    }
    lines
}

/// Plain-mode ticker bookkeeping.
#[derive(Debug, Default)]
pub struct PlainTicker {
    last_phase: Option<XflPhase>,
    last_bucket: i64,
}

/// One plain poll: write phase lines on change
/// and symbol lines on 5%-bucket crossings.
/// Public for deterministic ticker tests.
pub fn poll_plain(
    writer: &mut impl std::io::Write,
    state: &ProgressState,
    ticker: &mut PlainTicker,
) {
    let phase = state.current_phase();
    if ticker.last_phase != Some(phase) {
        ticker.last_phase = Some(phase);
        ticker.last_bucket = -1;
        if phase != XflPhase::Done {
            let _ = writeln!(writer, "ffdec: {}", phase.label());
        }
    }
    if phase == XflPhase::Symbols {
        let (done, total) = state.symbols();
        if total > 0 {
            let bucket =
                i64::try_from(done.saturating_mul(20).checked_div(total).unwrap_or(0)).unwrap_or(0);
            if bucket != ticker.last_bucket {
                ticker.last_bucket = bucket;
                let _ = writeln!(writer, "ffdec: converting symbols {done}/{total}");
            }
        }
    }
}

fn ticker_plain(state: &ProgressState) {
    let mut ticker = PlainTicker::default();
    loop {
        // Lock per poll only: holding it across the
        // run would block the main thread's own
        // stderr writes (warnings) — a deadlock.
        {
            let mut stderr = std::io::stderr().lock();
            poll_plain(&mut stderr, state, &mut ticker);
            let _ = stderr.flush();
        }
        if state.current_phase() == XflPhase::Done {
            break;
        }
        std::thread::sleep(POLL);
    }
}

/// Rich-mode ticker: one bar per phase in a
/// `MultiProgress` (spinners for instantaneous
/// phases, a counted bar with ETA for symbols).
/// The ticker thread owns every bar; it only
/// reads the shared atomics.
fn ticker_rich(state: &ProgressState) {
    use indicatif::{MultiProgress, ProgressBar, ProgressStyle};

    let multi = MultiProgress::new();
    let mut bars: Vec<(XflPhase, ProgressBar)> = Vec::new();
    for phase in XflPhase::ALL {
        if phase == XflPhase::Done {
            continue;
        }
        let bar = if phase == XflPhase::Symbols {
            let bar = ProgressBar::new(0);
            bar.set_style(
                ProgressStyle::with_template("{msg} {bar:28.cyan/blue} {pos}/{len} eta {eta}")
                    .unwrap_or_else(|_| ProgressStyle::default_bar()),
            );
            bar.set_message(phase.label().to_string());
            bar
        } else {
            let bar = ProgressBar::new_spinner();
            bar.set_style(
                ProgressStyle::with_template("{spinner} {msg}")
                    .unwrap_or_else(|_| ProgressStyle::default_spinner()),
            );
            bar.set_message(phase.label().to_string());
            bar
        };
        bars.push((phase, multi.add(bar)));
    }
    let mut last_phase: Option<XflPhase> = None;
    loop {
        let phase = state.current_phase();
        if last_phase != Some(phase) {
            for (bar_phase, bar) in &bars {
                if *bar_phase == phase {
                    bar.tick();
                } else if last_phase == Some(*bar_phase) {
                    bar.finish();
                }
            }
            last_phase = Some(phase);
        }
        let (done, total) = state.symbols();
        if total > 0
            && let Some((_, bar)) = bars.iter().find(|(p, _)| *p == XflPhase::Symbols)
        {
            bar.set_length(u64::try_from(total).unwrap_or(0));
            bar.set_position(u64::try_from(done).unwrap_or(0));
        }
        if let Some((_, bar)) = bars.iter().find(|(p, _)| *p == phase) {
            bar.tick();
        }
        if phase == XflPhase::Done {
            break;
        }
        std::thread::sleep(POLL);
    }
    for (_, bar) in &bars {
        bar.finish_and_clear();
    }
    multi.clear().ok();
}

//! Benchmark session wiring for the library build (FLEX-74 §10):
//! the tolerant `-benchmark` reading, the shared
//! `TimingBenchmark`/`NullBenchmark` session (`Compc.java:136-162`
//! boundaries), and the stdout drain/tail helpers.

use flex_compiler_core::{Benchmark, InstantClock, NullBenchmark, TimingBenchmark};

use crate::args::CompcArgs;

/// Tolerant `-benchmark` reading (covered-set shape, see
/// `config_args::toggles`): bare/`true`/`1` enable, `false`/`0` and
/// unparseable values disable (accepted, no timings).
fn benchmark_enabled(args: &CompcArgs) -> bool {
    match &args.benchmark {
        None => false,
        Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "" | "true" | "1"),
    }
}

/// Shared benchmark session for one `build()` call: armed
/// `TimingBenchmark` when enabled, `NullBenchmark` otherwise (marks
/// no-op, drains empty). Creation mirrors `Compc.java:161-162`
/// (`runBenchmark` + `startTime(PRECOMPILE)`).
pub(super) struct BenchSession {
    timing: TimingBenchmark<InstantClock>,
    null: NullBenchmark,
    enabled: bool,
}

impl BenchSession {
    pub(super) fn new(args: &CompcArgs) -> Self {
        let enabled = benchmark_enabled(args);
        let mut timing = TimingBenchmark::new(InstantClock::new());
        if enabled {
            timing.start_timed("precompile");
        }
        Self {
            timing,
            null: NullBenchmark,
            enabled,
        }
    }

    pub(super) fn bench(&mut self) -> &mut dyn Benchmark {
        if self.enabled {
            &mut self.timing
        } else {
            &mut self.null
        }
    }
}

/// Print every buffered benchmark line to stdout (mark order).
pub(super) fn drain_to(bench: &mut dyn Benchmark, stdout: &mut dyn std::fmt::Write) {
    for line in bench.drain_lines() {
        let _ = writeln!(stdout, "{line}");
    }
}

/// Java finally tail (`Compc.java:136-144`): `stopTime(POSTCOMPILE)`
/// + `totalTime()` + `peakMemoryUsage(true)`.
pub(super) fn finish_tail(bench: &mut dyn Benchmark, stdout: &mut dyn std::fmt::Write) {
    bench.stop_timed("postcompile");
    drain_to(bench, stdout);
    if let Some(line) = bench.total_line() {
        let _ = writeln!(stdout, "{line}");
    }
    if let Some(line) = bench.memory_line() {
        let _ = writeln!(stdout, "{line}");
    }
}

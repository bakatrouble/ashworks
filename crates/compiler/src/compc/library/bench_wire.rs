//! Benchmark session wiring for the library build (§10):
//! the tolerant `-benchmark` reading, the shared
//! `TimingBenchmark`/`NullBenchmark` session (`Compc.java:136-162`
//! boundaries), and the stdout drain/tail helpers.

use ash_driver::{Benchmark, InstantClock, NullBenchmark, TimingBenchmark};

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
    /// `enabled` is the resolved `<benchmark>` value (config-file
    /// layer under the tolerant CLI override, `crate::compc::config`).
    pub(super) fn new(enabled: bool) -> Self {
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

/// Error-path tail (Java finally, `Compc.java:136-144`): pending
/// marks emit (Java logs live), but the postcompile timer is NOT
/// stopped when errors exist; total/memory still print.
pub(super) fn finish_benchmark_on_error(
    bench: &mut dyn Benchmark,
    stdout: &mut dyn std::fmt::Write,
) {
    drain_to(bench, stdout);
    if let Some(line) = bench.total_line() {
        let _ = writeln!(stdout, "{line}");
    }
    if let Some(line) = bench.memory_line() {
        let _ = writeln!(stdout, "{line}");
    }
}

/// Java finally tail (`Compc.java:136-144`): `stopTime(POSTCOMPILE)`
/// + `totalTime()` + `peakMemoryUsage(true)`.
pub(super) fn finish_benchmark(bench: &mut dyn Benchmark, stdout: &mut dyn std::fmt::Write) {
    bench.stop_timed("postcompile");
    drain_to(bench, stdout);
    if let Some(line) = bench.total_line() {
        let _ = writeln!(stdout, "{line}");
    }
    if let Some(line) = bench.memory_line() {
        let _ = writeln!(stdout, "{line}");
    }
}

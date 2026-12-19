//! Timing hook: the `flex2.compiler.util.Benchmark` port
//! (`Benchmark.java`, message texts in `compiler_en.properties:343-347`).
//!
//! Java semantics mirrored by [`TimingBenchmark`]: one sequential
//! stopwatch (`benchmark`/`benchmark2` each log the duration since the
//! previous sequential call and reset it; `benchmark2` also logs the
//! running total since `begin`), plus named `startTime`/`stopTime`
//! timers (`precompile`/`postcompile`) that never reset the sequential
//! stopwatch. Durations are whole milliseconds (`currentTimeMillis`
//! differences); the sequential machine is only armed once the
//! benchmark object exists (`-benchmark`), and the driver-side marks
//! additionally gate on `benchmarkCompilerDetails` in the driver.
//! The clock is injected ([`BenchmarkClock`]) so formatter tests are
//! deterministic; production uses [`InstantClock`]. The Java
//! `timeFilter` suppression (`setTimeFilter`, OEM-only callers) is not
//! implemented: the CLI tools never set it (default 0 logs all).

use std::collections::HashMap;
use std::time::Instant;

/// Timing hook. Mirrors `flex2.compiler.util.Benchmark`
/// (`benchmark`/`benchmark2` gated by `benchmarkCompilerDetails`).
///
/// `mark` is the driver-side coarse mark (`benchmark2` of a
/// `CompileTime` text); the remaining methods are the CLI-side
/// Java call shapes. Defaults keep plain recorders/null sinks valid:
/// every extended method falls back to `mark` (or nothing).
pub trait Benchmark: Send {
    fn mark(&mut self, label: &str);

    /// Java `benchmark(message)` (plain `${message} ${time}ms`).
    fn mark_plain(&mut self, message: &str) {
        self.mark(message);
    }

    /// Java `benchmark2(message, …)` with a caller-supplied message
    /// (plain `${message} ${time}ms Running Total: ${total}ms`).
    fn mark_total(&mut self, message: &str) {
        self.mark(message);
    }

    /// Per-source mark (`benchmark2` of a `BatchTime` text). The
    /// default preserves the port's recorded label shape
    /// (`Stage:source`, used by the jobs-determinism tests).
    fn mark_source(&mut self, stage: &str, source: &str) {
        self.mark(&format!("{stage}:{source}"));
    }

    /// Java `startTime(id)` (named timer start; logs nothing).
    fn start_timed(&mut self, _id: &str) {}

    /// Java `stopTime(id, false)` (logs `${id}: ${duration}ms`).
    fn stop_timed(&mut self, _id: &str) {}

    /// Rendered lines recorded since the last drain (Java logs live
    /// via `ThreadLocalToolkit.log`; the port buffers per phase so
    /// stdout order is preserved without a logger callback).
    fn drain_lines(&mut self) -> Vec<String> {
        Vec::new()
    }

    /// Java `totalTime()` line (`Total time: ${time}ms`).
    fn total_line(&self) -> Option<String> {
        None
    }

    /// Java `peakMemoryUsage(true)` line. `None` = no line (the JVM
    /// pools have no port equivalent to measure; see
    /// [`TimingBenchmark::memory_line`]).
    fn memory_line(&self) -> Option<String> {
        None
    }
}

/// Discards all marks (benchmark disabled, the default).
pub struct NullBenchmark;

impl Benchmark for NullBenchmark {
    fn mark(&mut self, _label: &str) {}
}

/// Records marks in order — used by tests and `--benchmark` wiring.
#[derive(Debug, Default)]
pub struct RecordingBenchmark {
    pub marks: Vec<String>,
}

impl Benchmark for RecordingBenchmark {
    fn mark(&mut self, label: &str) {
        self.marks.push(label.to_string());
    }
}

/// Millisecond clock seam for [`TimingBenchmark`]. Java reads
/// `System.currentTimeMillis()` at every call; implementations return
/// a monotonic millisecond reading (only differences are observed).
pub trait BenchmarkClock {
    fn now_ms(&self) -> u64;
}

/// Production clock: monotonic `Instant` elapsed milliseconds
/// (truncated, like Java's millisecond differences).
#[derive(Debug)]
pub struct InstantClock {
    origin: Instant,
}

impl InstantClock {
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for InstantClock {
    fn default() -> Self {
        Self::new()
    }
}

impl BenchmarkClock for InstantClock {
    fn now_ms(&self) -> u64 {
        u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

/// Parse a `-benchmark-compiler-details` value (raw CLI text) into the
/// driver level: non-numeric or absent = 0 (off), negative = 0,
/// above 255 clamps (only the `> 0` / `> 4` thresholds are observed).
/// Java rejects a non-integer at config commit; the CLI layers keep
/// the tolerant accepted-and-ignored shape, so the level degrades
/// to off instead of erroring.
#[must_use]
pub fn benchmark_details_value(raw: Option<&str>) -> u8 {
    raw.and_then(|v| v.trim().parse::<i64>().ok())
        .map_or(0, benchmark_details_level)
}

/// Map a resolved Java `benchmarkCompilerDetails` int (config-file or
/// CLI layer) to the driver level: negative = 0 (off), above 255
/// clamps (only the `> 0` / `> 4` thresholds are observed).
#[must_use]
pub fn benchmark_details_level(value: i64) -> u8 {
    u8::try_from(value.clamp(0, 255)).unwrap_or(0)
}

/// Java-format timing sink (`Benchmark.java`): renders each mark to
/// its `compiler_en.properties` line shape at mark time.
///
/// Label mapping (driver marks): a coarse `mark(label)` renders the
/// `CompileTime` text (`Compiling phase ${phase}...`), except the
/// port's trailing `Output` mark, which renders nothing and does not
/// reset the sequential stopwatch — Java's `OutputTime` at the same
/// point is the `Files:` *plain* mark the CLIs emit next, and its
/// duration must span from the last `batch` mark. `mark_source`
/// renders the `BatchTime` text with Java's lowercase phase names;
/// stages Java never marks per-source (the `resolve*` stages) fall
/// back to a first-letter-lowercased stage name (documented port
/// adaptation, slice 2).
pub struct TimingBenchmark<C = InstantClock> {
    clock: C,
    begin: Option<u64>,
    last: Option<u64>,
    starts: HashMap<String, u64>,
    lines: Vec<String>,
}

impl<C: BenchmarkClock> TimingBenchmark<C> {
    /// New stopwatch, started immediately (Java `runBenchmark` →
    /// `resetBenchmark` → `start()`).
    #[must_use]
    pub fn new(clock: C) -> Self {
        let mut bench = Self {
            clock,
            begin: None,
            last: None,
            starts: HashMap::new(),
            lines: Vec::new(),
        };
        bench.start();
        bench
    }

    fn start(&mut self) {
        let now = self.clock.now_ms();
        self.begin = Some(now);
        self.last = Some(now);
    }

    /// Sequential step: `(duration since last sequential call,
    /// running total since begin)`. Mirrors `Benchmark.java:47-86`:
    /// with no armed stopwatch nothing logs and the call only arms
    /// `begin`/`start`.
    fn seq(&mut self) -> Option<(u64, u64)> {
        let now = self.clock.now_ms();
        let begin = *self.begin.get_or_insert(now);
        let last = self.last?;
        self.last = Some(now);
        Some((now.saturating_sub(last), now.saturating_sub(begin)))
    }
}

impl<C: BenchmarkClock + Send> Benchmark for TimingBenchmark<C> {
    fn mark(&mut self, label: &str) {
        if label == "Output" {
            return;
        }
        if let Some((dur, total)) = self.seq() {
            self.lines.push(format!(
                "Compiling phase {label}... {dur}ms Running Total: {total}ms"
            ));
        }
    }

    fn mark_plain(&mut self, message: &str) {
        if let Some((dur, _)) = self.seq() {
            self.lines.push(format!("{message} {dur}ms"));
        }
    }

    fn mark_total(&mut self, message: &str) {
        if let Some((dur, total)) = self.seq() {
            self.lines
                .push(format!("{message} {dur}ms Running Total: {total}ms"));
        }
    }

    fn mark_source(&mut self, stage: &str, source: &str) {
        if let Some((dur, total)) = self.seq() {
            self.lines.push(format!(
                "Compiling {source}, phase {}... {dur}ms Running Total: {total}ms",
                java_phase(stage)
            ));
        }
    }

    fn start_timed(&mut self, id: &str) {
        self.starts.insert(id.to_string(), self.clock.now_ms());
    }

    fn stop_timed(&mut self, id: &str) {
        if let Some(start) = self.starts.remove(id) {
            let dur = self.clock.now_ms().saturating_sub(start);
            self.lines.push(format!("{id}: {dur}ms"));
        }
    }

    fn drain_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.lines)
    }

    fn total_line(&self) -> Option<String> {
        let begin = self.begin?;
        let dur = self.clock.now_ms().saturating_sub(begin);
        Some(format!("Total time: {dur}ms"))
    }

    fn memory_line(&self) -> Option<String> {
        // No JVM heap/non-heap pools exist in the port. The line's
        // total carries the process peak RSS (VmHWM, integer MB like
        // Java's byte→MB division) as Heap with Non-Heap 0; when the
        // reading is unavailable the line is omitted rather than
        // fabricated.
        let mb = peak_rss_mb()?;
        Some(format!(
            "Peak memory usage: {mb} MB (Heap: {mb}, Non-Heap: 0)"
        ))
    }
}

/// Java `BatchTime` phase strings (`CompilerAPI.java:407-586`).
fn java_phase(stage: &str) -> String {
    match stage {
        "Preprocess" => "preprocess".to_string(),
        "Parse1" => "parse1".to_string(),
        "Parse2" => "parse2".to_string(),
        "Analyze1" => "analyze1".to_string(),
        "Analyze2" => "analyze2".to_string(),
        "Analyze3" => "analyze3".to_string(),
        "Analyze4" => "analyze4".to_string(),
        "Generate" => "generate".to_string(),
        "Postprocess" => "postprocess".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_ascii_lowercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

/// Peak RSS in whole MB from `/proc/self/status` (`VmHWM`), or `None`
/// off-Linux / unreadable / zero.
fn peak_rss_mb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb: u64 = rest.trim().strip_suffix("kB")?.trim().parse().ok()?;
            let mb = kb / 1024;
            return (mb > 0).then_some(mb);
        }
    }
    None
}

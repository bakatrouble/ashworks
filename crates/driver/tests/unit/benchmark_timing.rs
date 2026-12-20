//! Real Java-format benchmark timings (§10): `TimingBenchmark`
//! over an injected clock renders the exact `compiler_en.properties`
//! line shapes with sequential/running-total/id durations. No
//! wall-clock values are asserted — the manual clock pins formatter
//! arithmetic, the driver test asserts structure/order/monotonicity.

use std::cell::Cell;
use std::sync::{Arc, Mutex};

use flex_driver::{Benchmark, BenchmarkClock, Driver, TimingBenchmark, benchmark_details_value};
use flex_resolve::{
    CompilationUnit, CompileConfig, CompileError, CompilerSlot, NoPreLink, Source, SubCompiler,
    SymbolTable, mime,
};

/// Manual clock: now is whatever the test set it to.
#[derive(Clone)]
struct ManualClock(Arc<Mutex<u64>>);

impl ManualClock {
    fn new() -> (Self, Arc<Mutex<u64>>) {
        let cell = Arc::new(Mutex::new(0));
        (Self(cell.clone()), cell)
    }
}

impl BenchmarkClock for ManualClock {
    fn now_ms(&self) -> u64 {
        *self.0.lock().unwrap()
    }
}

/// Auto-advancing clock for driver compiles (each read +step).
struct StepClock {
    now: Cell<u64>,
    step: u64,
}

impl BenchmarkClock for StepClock {
    fn now_ms(&self) -> u64 {
        let v = self.now.get();
        self.now.set(v + self.step);
        v
    }
}

#[test]
fn formatter_exact_java_sequence() {
    let (clock, now) = ManualClock::new();
    let mut bench = TimingBenchmark::new(clock);
    bench.start_timed("precompile");
    *now.lock().unwrap() = 5;
    bench.mark_plain("Initial setup:");
    bench.mark_total("start loading swcs");
    *now.lock().unwrap() = 40;
    bench.mark_plain("Loaded 35 SWCs:");
    *now.lock().unwrap() = 50;
    bench.mark_total("validateCompilationUnits");
    bench.stop_timed("precompile");
    *now.lock().unwrap() = 150;
    bench.mark("Start");
    *now.lock().unwrap() = 157;
    bench.mark_source("Parse1", "Main.as");
    bench.mark("batch");
    *now.lock().unwrap() = 160;
    bench.mark_plain("Files: 5 Time:");
    bench.start_timed("postcompile");
    *now.lock().unwrap() = 180;
    bench.stop_timed("postcompile");
    assert_eq!(bench.total_line().as_deref(), Some("Total time: 180ms"));
    assert_eq!(
        bench.drain_lines(),
        vec![
            "Initial setup: 5ms",
            "start loading swcs 0ms Running Total: 5ms",
            "Loaded 35 SWCs: 35ms",
            "validateCompilationUnits 10ms Running Total: 50ms",
            "precompile: 50ms",
            "Compiling phase Start... 100ms Running Total: 150ms",
            "Compiling Main.as, phase parse1... 7ms Running Total: 157ms",
            "Compiling phase batch... 0ms Running Total: 157ms",
            "Files: 5 Time: 3ms",
            "postcompile: 20ms",
        ]
    );
    assert!(bench.drain_lines().is_empty(), "drain empties the buffer");
}

#[test]
fn output_mark_emits_nothing_and_keeps_span() {
    // Java's `OutputTime` is the CLI's plain `Files:` mark; the port's
    // trailing driver `Output` mark must not render nor reset the span.
    let (clock, now) = ManualClock::new();
    let mut bench = TimingBenchmark::new(clock);
    *now.lock().unwrap() = 10;
    bench.mark("Start");
    *now.lock().unwrap() = 20;
    bench.mark("Output");
    *now.lock().unwrap() = 35;
    bench.mark_plain("Files: 5 Time:");
    assert_eq!(
        bench.drain_lines(),
        vec![
            "Compiling phase Start... 10ms Running Total: 10ms",
            "Files: 5 Time: 25ms",
        ]
    );
}

#[test]
fn benchmark_details_value_clamps() {
    assert_eq!(benchmark_details_value(None), 0);
    assert_eq!(benchmark_details_value(Some("5")), 5);
    assert_eq!(benchmark_details_value(Some(" 2 ")), 2);
    assert_eq!(benchmark_details_value(Some("-3")), 0);
    assert_eq!(benchmark_details_value(Some("999")), 255);
    assert_eq!(benchmark_details_value(Some("abc")), 0);
}

/// Minimal fake sub-compiler (mirrors `driver.rs`): defines one class
/// and generates bytes so units reach `Done`.
struct FakeCompiler;

impl SubCompiler for FakeCompiler {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }
    fn is_supported(&self, mime: &str) -> bool {
        mime == mime::AS
    }
    fn preprocess(&self, _source: &Source) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse2(&self, _source: &Source, _unit: &mut CompilationUnit) -> Result<(), CompileError> {
        Ok(())
    }
    fn analyze(
        &self,
        _source: &Source,
        _pass: u8,
        _unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn postprocess(
        &self,
        _source: &Source,
        _unit: &mut CompilationUnit,
    ) -> Result<(), CompileError> {
        Ok(())
    }
    fn parse1(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.defs.add_top_level(flex_ids::QName::parse_any(&format!(
            "QName({})",
            unit.source_name
        )));
        Ok(())
    }
    fn generate(
        &self,
        _source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut SymbolTable,
    ) -> Result<(), CompileError> {
        unit.generated.set_bytes(vec![0xAB]);
        Ok(())
    }
}

fn compile_with(config: CompileConfig) -> Vec<String> {
    let fake = FakeCompiler;
    let mut bench = TimingBenchmark::new(StepClock {
        now: Cell::new(0),
        step: 3,
    });
    {
        let mut driver = Driver::new(config, vec![&fake as &dyn SubCompiler], &mut bench);
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        driver
            .compile(
                vec![Source::root("Main.as", mime::AS)],
                &mut symbols,
                &mut pre,
            )
            .expect("compile");
    }
    bench.drain_lines()
}

fn running_total(line: &str) -> u64 {
    line.rsplit("Running Total: ")
        .next()
        .and_then(|t| t.strip_suffix("ms"))
        .and_then(|t| t.parse().ok())
        .unwrap_or_else(|| panic!("no running total in {line:?}"))
}

#[test]
fn driver_details_lines_follow_java_order() {
    let lines = compile_with(CompileConfig {
        benchmark_details: 1,
        ..CompileConfig::default()
    });
    assert!(!lines.is_empty());
    for line in &lines {
        assert!(line.ends_with("ms"), "line shape: {line:?}");
        assert!(line.contains(" Running Total: "), "line shape: {line:?}");
    }
    let totals: Vec<u64> = lines.iter().map(|l| running_total(l)).collect();
    assert!(
        totals.windows(2).all(|w| w[0] <= w[1]),
        "running totals non-decreasing: {totals:?}"
    );
    let labels: Vec<String> = lines
        .iter()
        .filter_map(|l| l.strip_prefix("Compiling phase "))
        .map(|r| r.split("...").next().unwrap().to_string())
        .collect();
    let expected = [
        "Start",
        "addVerticesToGraphs",
        "GetCommonBuiltInClassesTime",
        "batch",
        "getMessagingClasses",
        "GetIncludeClassesTime",
        "GetIncludeResourcesTime",
        "PreLinkTime",
        "batch",
        "GetExtraSourcesTime",
        "batch",
    ];
    let mut rest = expected.iter();
    let mut next = rest.next();
    for label in &labels {
        if next.is_some_and(|want| label == want) {
            next = rest.next();
        }
    }
    assert!(next.is_none(), "phases out of Java order: {labels:?}");
    assert!(
        !labels.iter().any(|l| l == "Output"),
        "Output renders nothing: {labels:?}"
    );
}

#[test]
fn driver_details_verbose_includes_source_lines() {
    let lines = compile_with(CompileConfig {
        benchmark_details: 5,
        ..CompileConfig::default()
    });
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("Compiling Main.as, phase parse1... ")),
        "lines: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("Compiling Main.as, phase generate... ")),
        "lines: {lines:?}"
    );
}

#[test]
fn driver_details_verbose_includes_batch_boundary_marks() {
    // Java batch2 boundary marks (`CompilerAPI.java:404-431`): the
    // empty-source `start` then `init units` BatchTime lines lead
    // the per-source marks at details > 4, and never appear at 1.
    let lines = compile_with(CompileConfig {
        benchmark_details: 5,
        ..CompileConfig::default()
    });
    let start = lines
        .iter()
        .position(|l| l.starts_with("Compiling , phase start... "))
        .unwrap_or_else(|| panic!("start mark missing: {lines:?}"));
    let init = lines
        .iter()
        .position(|l| l.starts_with("Compiling , phase init units... "))
        .unwrap_or_else(|| panic!("init units mark missing: {lines:?}"));
    assert!(start < init, "start precedes init units: {lines:?}");
    let first_source = lines
        .iter()
        .position(|l| l.starts_with("Compiling Main.as, phase "))
        .expect("per-source lines present");
    assert!(init < first_source, "boundaries lead per-source: {lines:?}");
    let coarse = compile_with(CompileConfig {
        benchmark_details: 1,
        ..CompileConfig::default()
    });
    assert!(
        coarse.iter().all(|l| !l.starts_with("Compiling , phase ")),
        "details=1 has no boundary marks: {coarse:?}"
    );
}

#[test]
fn batch1_emits_no_per_source_marks() {
    // Java batch1 has no benchmark calls (`CompilerAPI.java:252-386`):
    // conservative compiles keep coarse marks but never per-source
    // lines, even at details > 4 (slice 16).
    let lines = compile_with(CompileConfig {
        conservative: true,
        benchmark_details: 5,
        ..CompileConfig::default()
    });
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("Compiling phase batch... ")),
        "coarse batch mark present: {lines:?}"
    );
    assert!(
        lines.iter().all(|l| !l.contains(", phase ")),
        "no per-source lines on batch1: {lines:?}"
    );
}

#[test]
fn driver_details_zero_emits_no_lines() {
    let lines = compile_with(CompileConfig::default());
    assert!(lines.is_empty(), "disabled details emit nothing: {lines:?}");
}

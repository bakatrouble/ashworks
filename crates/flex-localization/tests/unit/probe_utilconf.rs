//! Utilconf naming-probe adaptations: the `Benchmark` nested
//! message classes' localized texts (`Benchmark.java:308-392`
//! nested `BenchmarkText`/`BenchmarkTotalText`/`BenchmarkID`/
//! `TotalTime`/`MemoryUsage`, bundle keys in
//! `flex2/compiler_en.properties:343-347` under `util.Benchmark.*`).
//!
//! The timing/memory API itself (`benchmark`, `benchmark2`,
//! `startTime`/`stopTime`, `getMemoryUsageInBytes`) has no Rust
//! equivalent beyond the driver's label marks — recorded in
//! `docs/workflow/probe-adaptation.md`, utilconf slice. The
//! `AbstractLogger` level names and `CompilerMessage` shapes are
//! already covered in `probe_util_messages.rs`/`probe_logger.rs`
//! (flex-compiler-core) and not re-tested.

use flex_localization::format_en;

#[test]
fn benchmark_nested_texts_match_catalog() {
    // `BenchmarkText(message, time)`: "${message} ${time}ms".
    assert_eq!(
        format_en(
            "compiler.util.Benchmark.BenchmarkText",
            &[("message", "m1"), ("time", "12")]
        )
        .as_deref(),
        Some("m1 12ms")
    );
    // `BenchmarkTotalText(message, time, total)`:
    // "${message} ${time}ms Running Total: ${total}ms".
    assert_eq!(
        format_en(
            "compiler.util.Benchmark.BenchmarkTotalText",
            &[("message", "m2"), ("time", "3"), ("total", "42")]
        )
        .as_deref(),
        Some("m2 3ms Running Total: 42ms")
    );
    // `BenchmarkID(id, duration)`: "${id}: ${duration}ms".
    assert_eq!(
        format_en(
            "compiler.util.Benchmark.BenchmarkID",
            &[("id", "m1"), ("duration", "7")]
        )
        .as_deref(),
        Some("m1: 7ms")
    );
    // `TotalTime(time)`: "Total time: ${time}ms".
    assert_eq!(
        format_en("compiler.util.Benchmark.TotalTime", &[("time", "99")]).as_deref(),
        Some("Total time: 99ms")
    );
}

#[test]
fn benchmark_memory_usage_text_totals_heap_and_non_heap() {
    // `MemoryUsage(heap, nonHeap)` sets `total = heap + nonHeap`
    // (`Benchmark.java:369-374` ctor): the bundle renders all three
    // fields — heap 20 MiB + non-heap 22 MiB totals 42.
    assert_eq!(
        format_en(
            "compiler.util.Benchmark.MemoryUsage",
            &[("heap", "20"), ("nonHeap", "22"), ("total", "42")]
        )
        .as_deref(),
        Some("Peak memory usage: 42 MB (Heap: 20, Non-Heap: 22)")
    );
}

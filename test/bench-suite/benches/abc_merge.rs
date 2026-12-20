//! ABC merge benches: `ash_abc_core::merge_abcs` over pre-emitted ABC images
//! (emit cost is measured in `ash_abc_emit`; merge setup is untimed).

#![expect(
    clippy::expect_used,
    reason = "benchmark setup fails loudly on a broken fixture"
)]

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

fn emit_fixture(src: &str) -> Vec<u8> {
    let prog = ash_asc_parser::parser::parse(src).expect("fixture must parse");
    ash_abc_emit::emit_program(&prog)
        .expect("fixture must emit")
        .0
}

fn bench_abc_merge(c: &mut Criterion) {
    let mut group = c.benchmark_group("abc_merge");
    let abc_medium = emit_fixture(bench_suite::AS3_MEDIUM);
    let abc_second = emit_fixture(bench_suite::AS3_SECOND);
    let abc_tiny = emit_fixture("package { public class Tiny { public var x:int = 1; } }");
    let options = ash_abc_core::MergeOptions::default();
    let no_peephole = ash_abc_core::MergeOptions {
        peephole: false,
        ..ash_abc_core::MergeOptions::default()
    };

    group.bench_function(BenchmarkId::new("merge", "single"), |b| {
        let inputs: Vec<&[u8]> = vec![&abc_medium];
        b.iter(|| black_box(ash_abc_core::merge_abcs(black_box(&inputs), &options)));
    });
    group.bench_function(BenchmarkId::new("merge", "two"), |b| {
        let inputs: Vec<&[u8]> = vec![&abc_medium, &abc_second];
        b.iter(|| black_box(ash_abc_core::merge_abcs(black_box(&inputs), &options)));
    });
    group.bench_function(BenchmarkId::new("merge", "three"), |b| {
        let inputs: Vec<&[u8]> = vec![&abc_medium, &abc_second, &abc_tiny];
        b.iter(|| black_box(ash_abc_core::merge_abcs(black_box(&inputs), &options)));
    });
    group.bench_function(BenchmarkId::new("merge_no_peephole", "two"), |b| {
        let inputs: Vec<&[u8]> = vec![&abc_medium, &abc_second];
        b.iter(|| black_box(ash_abc_core::merge_abcs(black_box(&inputs), &no_peephole)));
    });

    group.finish();
}

criterion_group!(benches, bench_abc_merge);
criterion_main!(benches);

//! ABC emit benches: parsed `asc-frontend` program → ABC bytes via the
//! `abc` emitter (and the `flex-compiler-core` wrapper the driver calls).

#![expect(
    clippy::expect_used,
    reason = "benchmark setup fails loudly on a broken fixture"
)]

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

fn bench_abc_emit(c: &mut Criterion) {
    let mut group = c.benchmark_group("ash_abc_emit");
    let medium =
        ash_asc_parser::parser::parse(bench_suite::AS3_MEDIUM).expect("fixture must parse");
    let small = ash_asc_parser::parser::parse(bench_suite::AS3_SECOND).expect("fixture must parse");

    group.bench_function(BenchmarkId::new("emit_program", "small"), |b| {
        b.iter(|| black_box(ash_abc_emit::emit_program(black_box(&small))));
    });
    group.bench_function(BenchmarkId::new("emit_program", "medium"), |b| {
        b.iter(|| black_box(ash_abc_emit::emit_program(black_box(&medium))));
    });
    // The driver-facing wrapper with no external base chains (the
    // playerglobal-chain path loads its SWC map once per process and is
    // covered end-to-end by `scripts/run.sh`, not per-iteration here).
    group.bench_function(
        BenchmarkId::new("core_emit_program_abc_with_none", "medium"),
        |b| {
            b.iter(|| {
                black_box(ash_resolve::abc_emit::emit_program_abc_with(
                    black_box(&medium),
                    None,
                ))
            });
        },
    );

    group.finish();
}

criterion_group!(benches, bench_abc_emit);
criterion_main!(benches);

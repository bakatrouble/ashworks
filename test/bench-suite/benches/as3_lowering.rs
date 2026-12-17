//! AS3 lowering benches: `asc-frontend` AST → `flex-as3` mini AST,
//! class-info build, and the eight-extension pipeline (`run_all_phases`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "benchmark setup fails loudly on a broken fixture"
)]

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

fn bench_as3_lowering(c: &mut Criterion) {
    let mut group = c.benchmark_group("as3_lowering");
    let parsed = asc_frontend::parser::parse(bench_suite::AS3_MEDIUM).expect("fixture must parse");
    let lowered = flex_as3::lowering::lower_typed(&parsed, bench_suite::AS3_MEDIUM);
    let types = flex_as3::lowering::build_class_infos(&lowered);

    group.bench_function(BenchmarkId::new("lower_typed", "medium"), |b| {
        b.iter(|| {
            black_box(flex_as3::lowering::lower_typed(
                black_box(&parsed),
                black_box(bench_suite::AS3_MEDIUM),
            ))
        });
    });
    group.bench_function(BenchmarkId::new("build_class_infos", "medium"), |b| {
        b.iter(|| black_box(flex_as3::lowering::build_class_infos(black_box(&lowered))));
    });
    // `run_all_phases` mutates the program, so each iteration starts
    // from a fresh clone (clone cost is untimed setup via iter_batched).
    group.bench_function(BenchmarkId::new("run_all_phases", "medium"), |b| {
        b.iter_batched(
            || lowered.clone(),
            |mut fresh| black_box(flex_as3::run_all_phases(&mut fresh, &types)),
            criterion::BatchSize::SmallInput,
        );
    });

    group.finish();
}

criterion_group!(benches, bench_as3_lowering);
criterion_main!(benches);

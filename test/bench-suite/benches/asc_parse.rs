//! ASC frontend benches: lexer, single-error parse, recovery parse,
//! and the semantics resolver — all through public `asc-frontend` APIs.

#![expect(
    clippy::expect_used,
    reason = "benchmark setup fails loudly on a broken fixture"
)]

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

fn bench_asc_parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("asc_parse");

    group.bench_with_input(
        BenchmarkId::new("parse", "small"),
        &bench_suite::AS3_SECOND,
        |b, src| {
            b.iter(|| black_box(ash_asc_parser::parser::parse(black_box(src))));
        },
    );
    group.bench_with_input(
        BenchmarkId::new("parse", "medium"),
        &bench_suite::AS3_MEDIUM,
        |b, src| {
            b.iter(|| black_box(ash_asc_parser::parser::parse(black_box(src))));
        },
    );
    group.bench_with_input(
        BenchmarkId::new("parse_all", "medium"),
        &bench_suite::AS3_MEDIUM,
        |b, src| {
            b.iter(|| black_box(ash_asc_parser::parser::parse_all(black_box(src))));
        },
    );
    group.bench_with_input(
        BenchmarkId::new("tokenize", "medium"),
        &bench_suite::AS3_MEDIUM,
        |b, src| {
            b.iter(|| black_box(ash_asc_parser::lexer::tokenize(black_box(src))));
        },
    );

    // Semantics: scopes + import resolution over the pre-parsed program
    // (parsing itself is measured by the groups above).
    let program =
        ash_asc_parser::parser::parse(bench_suite::AS3_MEDIUM).expect("fixture must parse");
    group.bench_with_input(
        BenchmarkId::new("semantics", "medium"),
        &program,
        |b, prog| {
            b.iter(|| {
                let mut resolver = ash_asc_semantics::semantics::Resolver::new();
                resolver.add_source("Bench.as", black_box(prog));
                black_box(resolver.finish())
            });
        },
    );

    group.finish();
}

criterion_group!(benches, bench_asc_parse);
criterion_main!(benches);

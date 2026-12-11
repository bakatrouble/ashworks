//! MXML benches: DOM parse, DOM → AS3 codegen, and the combined
//! parse+generate — through public `flex-mxml` APIs. The generated
//! `Time:` header is pinned so the clock is not part of the timing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "benchmark setup fails loudly on a broken fixture"
)]

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};

fn test_opts(class: &str) -> flex_mxml::GenOptions {
    flex_mxml::GenOptions::new("", class).with_timestamp("1970.01.01 00:00:00 UTC")
}

fn bench_mxml(c: &mut Criterion) {
    let mut group = c.benchmark_group("mxml");
    let opts = test_opts("BenchApp");
    let doc = flex_mxml::parse(bench_suite::MXML_MEDIUM).expect("fixture must parse");

    group.bench_function(BenchmarkId::new("parse", "medium"), |b| {
        b.iter(|| black_box(flex_mxml::parse(black_box(bench_suite::MXML_MEDIUM))));
    });
    group.bench_function(BenchmarkId::new("generate", "medium"), |b| {
        b.iter(|| black_box(flex_mxml::generate(black_box(&doc), &opts)));
    });
    group.bench_function(BenchmarkId::new("parse_and_generate", "medium"), |b| {
        b.iter(|| {
            black_box(flex_mxml::parse_and_generate(
                black_box(bench_suite::MXML_MEDIUM),
                &opts,
            ))
        });
    });

    // Optional real-corpus input when the SDK source tree is present;
    // probed once here and skipped (not failed) when generation is
    // outside the spike subset.
    let hello_path =
        bench_suite::sdk_src("frameworks/tests/basicTests/spark/views/HelloWorld.mxml");
    if let Ok(src) = std::fs::read_to_string(&hello_path) {
        let file_opts = test_opts("HelloWorld");
        if flex_mxml::parse_and_generate(&src, &file_opts).is_ok() {
            group.bench_with_input(
                BenchmarkId::new("parse", "file_hello_world"),
                &src,
                |b, s| {
                    b.iter(|| black_box(flex_mxml::parse(black_box(s))));
                },
            );
            group.bench_with_input(
                BenchmarkId::new("parse_and_generate", "file_hello_world"),
                &src,
                |b, s| {
                    b.iter(|| black_box(flex_mxml::parse_and_generate(black_box(s), &file_opts)));
                },
            );
        }
    }

    group.finish();
}

criterion_group!(benches, bench_mxml);
criterion_main!(benches);

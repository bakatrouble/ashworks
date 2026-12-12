//! SWC read benches: ZIP open + `catalog.xml` parse, catalog-only
//! parse, `SwcGroup` index build, and `library.swf` verification —
//! through public `flex-swc` APIs over the real `framework.swc` when
//! the binary SDK is present, else a small synthetic SWC built here.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "benchmark setup fails loudly on a broken fixture"
)]

use std::hint::black_box;
use std::io::{Cursor, Write as _};
use std::path::PathBuf;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

/// Real `framework.swc` when present; otherwise a synthetic SWC
/// (catalog only) written once per process id under the temp dir.
fn swc_fixture_path() -> PathBuf {
    let real = bench_suite::default_swc();
    if real.is_file() {
        return real;
    }
    let path =
        std::env::temp_dir().join(format!("bench-suite-synthetic-{}.swc", std::process::id()));
    if path.is_file() {
        return path;
    }
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default();
        writer
            .start_file(flex_swc::CATALOG_XML, opts)
            .expect("zip entry");
        writer
            .write_all(bench_suite::CATALOG_XML.as_bytes())
            .expect("zip write");
        writer.finish().expect("zip finish");
    }
    std::fs::write(&path, buf.into_inner()).expect("write synthetic swc");
    path
}

fn bench_swc_read(c: &mut Criterion) {
    let mut group = c.benchmark_group("swc_read");
    let path = swc_fixture_path();
    let archive = flex_swc::SwcArchive::open(&path).expect("fixture swc must open");
    let catalog_text = archive.catalog_bytes().map_or_else(
        || bench_suite::CATALOG_XML.to_string(),
        |b| String::from_utf8_lossy(b).into_owned(),
    );
    let mut cache = flex_swc::SwcCache::new();
    let location = cache.load(&path).expect("fixture swc must cache");
    let locations = vec![location];
    let has_library = archive.library_bytes(flex_swc::LIBRARY_SWF).is_some();

    group.bench_function(
        BenchmarkId::new("open_and_parse_catalog", "framework"),
        |b| {
            b.iter(|| {
                let opened = flex_swc::SwcArchive::open(black_box(&path)).expect("swc must open");
                black_box(opened.parse_catalog().expect("catalog must parse"))
            });
        },
    );
    group.bench_function(BenchmarkId::new("parse_catalog_xml", "string"), |b| {
        b.iter(|| black_box(flex_swc::parse_catalog_xml(black_box(&catalog_text))));
    });
    group.bench_function(BenchmarkId::new("group_from_cache", "framework"), |b| {
        b.iter(|| {
            black_box(flex_swc::SwcGroup::from_cache(
                black_box(&cache),
                black_box(&locations),
            ))
        });
    });
    if has_library {
        group.bench_function(BenchmarkId::new("verify_library_swf", "framework"), |b| {
            b.iter(|| {
                black_box(
                    archive
                        .verify_library_swf(flex_swc::LIBRARY_SWF)
                        .expect("library swf must verify"),
                )
            });
        });
    }

    group.finish();
}

criterion_group!(benches, bench_swc_read);
criterion_main!(benches);

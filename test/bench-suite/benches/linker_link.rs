//! Linker benches: `flex_linker::link` (units → SWF bytes) and
//! `link_console` (units → ordered ABC list) over pre-emitted units.

#![expect(
    clippy::expect_used,
    reason = "benchmark setup fails loudly on a broken fixture"
)]

use std::collections::HashSet;
use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

fn emit_tiny(class: &str, base: Option<&str>) -> Vec<u8> {
    let src = match base {
        Some(base) => format!(
            "package pkg {{ public class {class} extends {base} {{ public function probe():int {{ return 1; }} }} }}"
        ),
        None => format!(
            "package pkg {{ public class {class} {{ public function probe():int {{ return 1; }} }} }}"
        ),
    };
    let prog = asc_parser::parser::parse(&src).expect("link fixture must parse");
    abc_emit::emit_program(&prog)
        .expect("link fixture must emit")
        .0
}

fn unit(
    name: &str,
    def: &str,
    abc: Vec<u8>,
    inherits: &[&str],
    is_root: bool,
) -> flex_linker::LinkUnit {
    let mut u = flex_linker::LinkUnit::new(name, &[def], abc, is_root);
    u.inherits = inherits
        .iter()
        .map(|name| flex_ids::QName::parse_any(name))
        .collect();
    u
}

fn small_units() -> Vec<flex_linker::LinkUnit> {
    vec![
        unit("Base", "pkg.Base", emit_tiny("Base", None), &[], false),
        unit(
            "Mid",
            "pkg.Mid",
            emit_tiny("Mid", Some("Base")),
            &["pkg.Base"],
            false,
        ),
        unit(
            "Main",
            "pkg.Main",
            emit_tiny("Main", Some("Mid")),
            &["pkg.Mid"],
            true,
        ),
    ]
}

fn chain_units(n: usize) -> Vec<flex_linker::LinkUnit> {
    let mut units = Vec::with_capacity(n);
    for i in 0..n {
        let class = format!("Unit{i}");
        let def = format!("pkg.Unit{i}");
        let (base, inherits): (Option<String>, Vec<flex_ids::QName>) = if i == 0 {
            (None, Vec::new())
        } else {
            (
                Some(format!("Unit{}", i - 1)),
                vec![flex_ids::QName::parse_any(&format!("pkg.Unit{}", i - 1))],
            )
        };
        let mut u = flex_linker::LinkUnit::new(
            &class,
            &[&def],
            emit_tiny(&class, base.as_deref()),
            i + 1 == n,
        );
        u.inherits = inherits;
        units.push(u);
    }
    units
}

fn bench_linker_link(c: &mut Criterion) {
    let mut group = c.benchmark_group("linker_link");
    let externs: HashSet<String> = HashSet::new();

    let small = small_units();
    let small_config = flex_linker::LinkConfig {
        root_class: "pkg.Main".to_string(),
        ..flex_linker::LinkConfig::default()
    };
    group.bench_function(BenchmarkId::new("link", "units3"), |b| {
        b.iter(|| {
            black_box(flex_linker::link(
                black_box(&small),
                &small_config,
                None,
                &externs,
                None,
            ))
        });
    });
    group.bench_function(BenchmarkId::new("link_console", "units3"), |b| {
        b.iter(|| black_box(flex_linker::link_console(black_box(&small))));
    });

    let chain = chain_units(32);
    let chain_config = flex_linker::LinkConfig {
        root_class: "pkg.Unit31".to_string(),
        ..flex_linker::LinkConfig::default()
    };
    group.bench_function(BenchmarkId::new("link", "units32_chain"), |b| {
        b.iter(|| {
            black_box(flex_linker::link(
                black_box(&chain),
                &chain_config,
                None,
                &externs,
                None,
            ))
        });
    });
    group.bench_function(BenchmarkId::new("link_console", "units32_chain"), |b| {
        b.iter(|| black_box(flex_linker::link_console(black_box(&chain))));
    });

    group.finish();
}

criterion_group!(benches, bench_linker_link);
criterion_main!(benches);

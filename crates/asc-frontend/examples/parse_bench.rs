//! Parse-only benchmark: times `parser::parse_all` (recovery, the
//! driver path) and `parser::parse` (fail-fast) over the given files.
//! Build with `--features chumsky-spike` and toggle parsers with
//! `ASC_PARSER=chumsky` (spike) vs unset (production) — same binary.
//! A `-` argument benches the empty input (grammar-build cost proxy
//! for the spike, which rebuilds its combinators per parse).
//!
//! Run: `cargo run --release -p asc-frontend --features chumsky-spike \
//!   --example parse_bench -- <files...>`

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    reason = "benchmark harness: fail loudly on unreadable inputs; timings are approximate"
)]

use std::hint::black_box;
use std::time::{Duration, Instant};

fn run_once(src: &str, all: bool) {
    if all {
        let _ = black_box(asc_frontend::parser::parse_all(black_box(src)));
    } else {
        let _ = black_box(asc_frontend::parser::parse(black_box(src)));
    }
}

fn bench_one(label: &str, src: &str, all: bool) -> (u64, f64) {
    // Warmup (grammar construction happens per call in the spike).
    run_once(src, all);
    let mut iters: u64 = 0;
    let start = Instant::now();
    loop {
        run_once(black_box(src), all);
        iters += 1;
        if start.elapsed() >= Duration::from_millis(1000) || iters >= 5000 {
            break;
        }
    }
    let total_us = start.elapsed().as_micros() as f64;
    let per_iter = total_us / iters as f64;
    println!(
        "{label}\t{}\t{}\t{iters}\t{per_iter:.1}",
        src.len(),
        if all { "parse_all" } else { "parse" }
    );
    (iters, per_iter)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert!(!args.is_empty(), "usage: parse_bench <files...>");
    for arg in &args {
        let (label, src) = if arg == "-" {
            ("empty".to_string(), String::new())
        } else {
            (
                arg.clone(),
                std::fs::read_to_string(arg).expect("read bench input"),
            )
        };
        bench_one(&label, &src, true);
        bench_one(&label, &src, false);
    }
}

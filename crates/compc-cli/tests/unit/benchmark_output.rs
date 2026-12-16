//! `-benchmark` output wiring (FLEX-74 §10): real Java-format
//! timings around the payload compile + export. Structure only —
//! line shapes in Java order and digit-ms values; no wall-clock
//! assertion. The `Files:` count depends on the hermetic driver
//! outcome (payload compile failures fall back silently), so it is
//! not pinned here; the phase/stage/export/tail shape is.

use compc_cli::args::CompcArgs;
use compc_cli::config::Config;
use compc_cli::library;
use compc_cli::roots::{RootSource, Roots};

fn run(extra: &[String]) -> (String, String) {
    let dir = std::env::current_dir().unwrap().join(format!(
        ".compc-bench-{}-{}",
        std::process::id(),
        extra.len()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("com")).unwrap();
    // Empty flexlib libs dir: the payload flexlib load succeeds with
    // zero locations (a missing dir fails the load and the payload
    // compile is skipped wholesale).
    std::fs::create_dir_all(dir.join("flexlib/libs")).unwrap();
    let helper = dir.join("com/Helper.as");
    std::fs::write(
        &helper,
        "package com { public class Helper { public function Helper() {} } }\n",
    )
    .unwrap();
    let out = dir.join("out.swc");
    let mut cli: Vec<String> = vec![format!("-output={}", out.display())];
    cli.extend(extra.iter().cloned());
    let args = CompcArgs::parse(&cli).expect("parse");
    let config = Config {
        flexlib: dir.join("flexlib").to_string_lossy().into_owned(),
        target_player: "11.1".to_string(),
        locales: Vec::new(),
        library_path: Vec::new(),
        keep_as3_metadata: Vec::new(),
        debug: true,
        omit_trace_statements: true,
        optimize: true,
        strict: true,
        allow_source_path_overlap: false,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources: vec![RootSource {
            path: helper,
            qname: "com:Helper".to_string(),
            source_name: "com/Helper".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (stdout, stderr)
}

fn assert_subsequence(lines: &[&str], prefixes: &[&str], stdout: &str) {
    let mut at = 0;
    for want in prefixes {
        let found = lines[at..].iter().position(|l| l.starts_with(want));
        assert!(
            found.is_some(),
            "missing {want:?} after offset {at} in:\n{stdout}"
        );
        at += found.unwrap() + 1;
    }
}

/// True when some digit run on the line is immediately followed by `ms`.
fn has_digit_ms(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if line[j..].starts_with("ms") {
                return true;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    false
}

#[test]
fn compc_benchmark_details_output_structure() {
    // Details 5: stage lines, coarse + per-source phase lines, the
    // Exporting line, and the postcompile/total/memory tail.
    let (stdout, stderr) = run(&[
        "-benchmark=true".to_string(),
        "-benchmark-compiler-details=5".to_string(),
    ]);
    let lines: Vec<&str> = stdout.lines().collect();
    assert_subsequence(
        &lines,
        &[
            "Initial setup: ",
            "start loading swcs ",
            "Loaded ",
            "precompile: ",
            "Compiling phase Start... ",
            "Exporting ",
            "postcompile: ",
            "Total time: ",
            "Peak memory usage: ",
        ],
        &stdout,
    );
    for line in &lines {
        if line.contains("ms") && !line.starts_with("Peak memory") {
            assert!(
                has_digit_ms(line),
                "ms shape broken: {line:?}\nstderr: {stderr}"
            );
        }
    }
    let totals: Vec<u64> = lines
        .iter()
        .filter_map(|l| l.split("Running Total: ").nth(1))
        .map(|t| {
            t.strip_suffix("ms")
                .expect("total ends ms")
                .parse()
                .expect("total digits")
        })
        .collect();
    assert!(
        totals.windows(2).all(|w| w[0] <= w[1]),
        "running totals non-decreasing: {totals:?}\n{stdout}"
    );
    // Benchmark off: no timing lines at all.
    let (off, _err) = run(&[]);
    assert!(
        !off.contains("ms") && !off.contains("Compiling phase"),
        "benchmark off must stay silent:\n{off}"
    );
}

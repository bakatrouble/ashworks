//! `-benchmark` output wiring (§10): real Java-format
//! timings around the payload compile + export. Structure only —
//! line shapes in Java order and digit-ms values; no wall-clock
//! assertion. The `Files:` count depends on the hermetic driver
//! outcome (payload compile failures fall back silently), so it is
//! not pinned here; the phase/stage/export/tail shape is.

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::compc::config::Config;
use ash_compiler::compc::config::resolve;
use ash_compiler::compc::config::token_context;
use ash_compiler::compc::library;
use ash_compiler::compc::roots::{RootSource, Roots};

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
    let args = CompcInvocation::parse(&cli).expect("parse");
    // Mirror the resolved-config layer for the CLI-only runs below
    // (file-layer runs resolve through `crate::config::resolve`).
    let benchmark = matches!(
        args.benchmark.as_deref(),
        Some(v) if matches!(v.trim().to_ascii_lowercase().as_str(), "" | "true" | "1")
    );
    let benchmark_compiler_details: i64 = args
        .benchmark_compiler_details
        .as_deref()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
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
        benchmark,
        benchmark_compiler_details,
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

/// True when some non-path whitespace token is a `<digits>ms`
/// timing token. Path tokens (containing `/` or `\`) never count:
/// run-time-resolved fixture paths may contain the substring `ms`
/// (e.g. a `wt-javaisms` worktree) without being timings.
fn has_timing_token(text: &str) -> bool {
    text.split_whitespace().any(|token| {
        !token.contains('/')
            && !token.contains('\\')
            && token
                .strip_suffix("ms")
                .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Every non-path whitespace token containing `ms` must be a
/// `<digits>ms` timing token (see [`has_timing_token`]).
fn assert_ms_token_shapes(lines: &[&str]) {
    for line in lines {
        for token in line.split_whitespace() {
            if token.contains('/') || token.contains('\\') {
                continue;
            }
            if token.contains("ms") {
                assert!(
                    token
                        .strip_suffix("ms")
                        .is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())),
                    "ms shape broken: {line:?}"
                );
            }
        }
    }
}

#[test]
fn compc_benchmark_details_output_structure() {
    // Details 5: stage lines, coarse + per-source phase lines, the
    // Exporting line, and the postcompile/total/memory tail.
    let (stdout, _stderr) = run(&[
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
    assert_ms_token_shapes(&lines);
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
        !has_timing_token(&off) && !off.contains("Compiling phase"),
        "benchmark off must stay silent:\n{off}"
    );
}

/// Stage + build with the config resolved through the real file
/// layer (`crate::config::resolve`): `config_xml` is written to a
/// `-load-config` file, `extra` carries CLI benchmark flags.
fn run_with_config(extra: &[String], config_xml: &str, tag: &str) -> String {
    let dir = std::env::current_dir()
        .unwrap()
        .join(format!(".compc-bench-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("com")).unwrap();
    std::fs::create_dir_all(dir.join("flexlib/libs")).unwrap();
    let helper = dir.join("com/Helper.as");
    std::fs::write(
        &helper,
        "package com { public class Helper { public function Helper() {} } }\n",
    )
    .unwrap();
    let cfg_path = dir.join("bench-config.xml");
    std::fs::write(&cfg_path, config_xml).unwrap();
    let mut cli: Vec<String> = vec![
        format!("-output={}", dir.join("out.swc").display()),
        format!(
            "--flexlib={}",
            dir.join("flexlib").to_string_lossy().into_owned()
        ),
        format!("-load-config={}", cfg_path.display()),
    ];
    cli.extend(extra.iter().cloned());
    let args_bench = CompcInvocation::parse(&cli).expect("parse");
    let tokens = token_context(&args_bench);
    let mut sink = String::new();
    let mut err_sink = String::new();
    let config = resolve(&args_bench, &tokens, &mut sink, &mut err_sink).expect("resolve");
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
    library::build(&args_bench, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    stdout
}

#[test]
fn compc_benchmark_config_file_layer_and_cli_precedence() {
    // File layer (slice 12): <benchmark>/<benchmark-compiler-details>
    // enable details output with no CLI benchmark flags; CLI wins
    // both ways.
    let xml = "<flex-config>\
        <benchmark>true</benchmark>\
        <benchmark-compiler-details>5</benchmark-compiler-details>\
        </flex-config>";
    let file_only = run_with_config(&[], xml, "file");
    assert!(
        file_only.contains("Compiling phase Start... "),
        "file-enabled coarse lines missing:\n{file_only}"
    );
    assert!(
        file_only.contains(", phase generate... "),
        "file-enabled per-source lines missing:\n{file_only}"
    );
    let cli_off = run_with_config(&["-benchmark=false".to_string()], xml, "off");
    assert!(
        !cli_off.contains("Initial setup:"),
        "CLI off must silence file-on benchmark:\n{cli_off}"
    );
    let cli_low = run_with_config(&["-benchmark-compiler-details=1".to_string()], xml, "low");
    assert!(
        cli_low.contains("Compiling phase Start... "),
        "CLI details=1 keeps coarse lines:\n{cli_low}"
    );
    assert!(
        !cli_low.contains(", phase generate... "),
        "CLI details=1 must drop per-source lines:\n{cli_low}"
    );
}

#[test]
fn compc_files_counts_prelink_pulled_sources() {
    // `Files:` is the driver's final source count incl. the
    // PreLink-pulled Helper (Foo root + Helper pulled + generated
    // root class = 3), never the compile-entry length (2).
    let dir = std::env::current_dir()
        .unwrap()
        .join(format!(".compc-bench-pull-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("com/acme")).unwrap();
    std::fs::create_dir_all(dir.join("flexlib/libs")).unwrap();
    let foo = dir.join("com/acme/Foo.as");
    std::fs::write(
        &foo,
        "package com.acme { import com.acme.Helper; \
         public class Foo { public var helper: Helper; public function Foo() {} } }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("com/acme/Helper.as"),
        "package com.acme { public class Helper { public function Helper() {} } }\n",
    )
    .unwrap();
    let cli: Vec<String> = vec![
        format!("-output={}", dir.join("out.swc").display()),
        format!("-source-path={}", dir.display()),
        "-benchmark=true".to_string(),
    ];
    let args = CompcInvocation::parse(&cli).expect("parse");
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
        benchmark: true,
        benchmark_compiler_details: 0,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources: vec![RootSource {
            path: foo,
            qname: "com.acme:Foo".to_string(),
            source_name: "com/acme/Foo".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    library::build(&args, &config, &roots, &mut stdout, &mut stderr).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        stdout.contains("Files: 3 Time:"),
        "pulled sources must count in Files: (Foo + Helper + root):\n{stdout}\nstderr: {stderr}"
    );
}

#[test]
fn compc_benchmark_error_tail_prints_total_without_postcompile() {
    // Java finally (`Compc.java:136-144`): a failing build still
    // prints total/memory; the postcompile timer is not stopped
    // when errors exist.
    let dir = std::env::current_dir()
        .unwrap()
        .join(format!(".compc-bench-err-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("flexlib/libs")).unwrap();
    let cli: Vec<String> = vec![
        format!("-output={}", dir.join("out.swc").display()),
        "-benchmark=true".to_string(),
    ];
    let args = CompcInvocation::parse(&cli).expect("parse");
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
        benchmark: true,
        benchmark_compiler_details: 0,
        texts: Vec::new(),
    };
    let roots = Roots {
        sources: vec![RootSource {
            path: dir.join("com/Missing.as"),
            qname: "com:Missing".to_string(),
            source_name: "com/Missing".to_string(),
        }],
        components: Vec::new(),
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    let result = library::build(&args, &config, &roots, &mut stdout, &mut stderr);
    assert!(result.is_err(), "missing source must fail the build");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(stdout.contains("Total time: "), "error total:\n{stdout}");
    assert!(
        stdout.contains("Peak memory usage: "),
        "error memory:\n{stdout}"
    );
    assert!(
        !stdout.contains("postcompile:"),
        "no postcompile stop on error:\n{stdout}"
    );
}

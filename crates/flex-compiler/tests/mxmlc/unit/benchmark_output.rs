//! `-benchmark` structure tests (FLEX-74 §10): real Java-format
//! timings. Structure only — line shapes, Java order, digit-ms
//! values, non-decreasing running totals. No wall-clock assertion.

use std::process::ExitCode;

use super::check_mode::{compile, run_both, scratch};

/// Mask digit-ms runs (`12ms` -> `<N>ms`) for real-timing parity.
fn mask_ms(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if text[j..].starts_with("ms") {
                out.extend_from_slice(b"<N>ms");
                i = j + 2;
                continue;
            }
            out.extend_from_slice(&bytes[i..j]);
            i = j;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// Every non-path whitespace token containing `ms` must be a
/// `<digits>ms` timing token. Path tokens (containing `/` or `\`)
/// are skipped: run-time-resolved fixture paths may contain the
/// substring `ms` (e.g. a `wt-javaisms` worktree) without being
/// timings (FLEX-268).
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

#[test]
fn benchmark_details_output_structure() {
    // Real Java-format timings (FLEX-74 §10): structure only — line
    // shapes, Java order, digit-ms values, non-decreasing running
    // totals. No wall-clock value is ever asserted.
    let dir = scratch("bench-details");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let run = |extra: &[&str]| {
        let owned: Vec<String> = extra.iter().map(|s| (*s).to_string()).collect();
        let (code, out, err) = compile(&dir, "Solo.as", &owned, false);
        assert_eq!(code, ExitCode::SUCCESS, "{err}");
        out
    };
    // Details off: the plain -benchmark shape only (no phase lines).
    let plain = run(&["-benchmark=true"]);
    assert!(
        !plain.contains("Compiling phase"),
        "details off must not emit phase lines:\n{plain}"
    );
    assert_subsequence(
        &plain.lines().collect::<Vec<_>>(),
        &[
            "Initial setup: ",
            "start loading swcs ",
            "Loaded ",
            "precompile: ",
            "Files: ",
            "Linking...",
            "Optimizing...",
            "SWF Encoding...",
            "postcompile: ",
            "Total time: ",
            "Peak memory usage: ",
        ],
        &plain,
    );
    // Details 1: coarse phase lines in Java compile order.
    let coarse = run(&["-benchmark=true", "-benchmark-compiler-details=1"]);
    let lines: Vec<&str> = coarse.lines().collect();
    assert_subsequence(
        &lines,
        &[
            "Initial setup: ",
            "start loading swcs ",
            "Loaded ",
            "precompile: ",
            "Compiling phase Start... ",
            "Compiling phase addVerticesToGraphs... ",
            "Compiling phase GetCommonBuiltInClassesTime... ",
            "Compiling phase batch... ",
            "Compiling phase getMessagingClasses... ",
            "Compiling phase GetIncludeClassesTime... ",
            "Compiling phase GetIncludeResourcesTime... ",
            "Files: ",
            "Linking...",
            "SWF Encoding...",
            "postcompile: ",
            "Total time: ",
            "Peak memory usage: ",
        ],
        &coarse,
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
    assert!(totals.len() >= 2, "totals present: {coarse}");
    assert!(
        totals.windows(2).all(|w| w[0] <= w[1]),
        "running totals non-decreasing: {totals:?}\n{coarse}"
    );
    // Details 5: per-source BatchTime lines appear.
    let verbose = run(&["-benchmark=true", "-benchmark-compiler-details=5"]);
    assert!(
        verbose.contains(", phase generate... "),
        "per-source generate line missing:\n{verbose}"
    );
    assert!(
        verbose.contains(", phase parse1... "),
        "per-source parse1 line missing:\n{verbose}"
    );
}

#[test]
fn benchmark_config_file_layer_and_cli_precedence() {
    // File layer (FLEX-74 slice 12): <benchmark>/<benchmark-compiler-details>
    // in a --load-config file enable details output with no CLI
    // benchmark flags; CLI args win over file values in both
    // directions (Java `Configuration` layering).
    let dir = scratch("bench-file");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let config_path = dir.join("bench-config.xml");
    std::fs::write(
        &config_path,
        "<?xml version=\"1.0\"?>\n<flex-config>\n\
         <benchmark>true</benchmark>\n\
         <benchmark-compiler-details>5</benchmark-compiler-details>\n\
         </flex-config>\n",
    )
    .unwrap();
    let load = format!("--load-config={}", config_path.display());
    let run = |extra: &[&str]| {
        let mut owned: Vec<String> = vec![load.clone()];
        owned.extend(extra.iter().map(|s| (*s).to_string()));
        let (code, out, err) = compile(&dir, "Solo.as", &owned, false);
        assert_eq!(code, ExitCode::SUCCESS, "{err}");
        out
    };
    // File only: details output (coarse + per-source) with no CLI flags.
    let file_only = run(&[]);
    assert!(
        file_only.contains("Compiling phase Start... "),
        "file-enabled coarse lines missing:\n{file_only}"
    );
    assert!(
        file_only.contains(", phase generate... "),
        "file-enabled per-source lines missing:\n{file_only}"
    );
    // CLI -benchmark=false overrides file true: silent.
    let cli_off = run(&["-benchmark=false"]);
    assert!(
        !cli_off.contains("Initial setup:"),
        "CLI off must silence file-on benchmark:\n{cli_off}"
    );
    // CLI details=1 overrides file 5: coarse only, no per-source.
    let cli_low = run(&["-benchmark-compiler-details=1"]);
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
fn benchmark_error_output_exact_parity() {
    // `Files:` stays in check mode; error matches byte-for-byte,
    // real timings match modulo ms values.
    let dir = scratch("bench-err");
    std::fs::write(
        dir.join("SwfMetaApp.as"),
        "package {\n [SWF(scriptRecursionLimit=\"abc\")]\n public class SwfMetaApp { public function SwfMetaApp() {} } }\n",
    )
    .unwrap();
    let extra = vec!["-benchmark=true".to_string()];
    let (normal, check) = run_both(&dir, "SwfMetaApp.as", &extra);
    assert_eq!(normal.0, ExitCode::from(1), "normal stderr: {}", normal.2);
    assert_eq!(check.0, ExitCode::from(1), "check stderr: {}", check.2);
    assert_eq!(check.2, normal.2, "stderr parity");
    // Normal mode appends the Java finally tail on error (total +
    // memory, no postcompile stop); check mode keeps its port-only
    // tail suppression. Compare modulo those two lines.
    assert!(
        normal.1.contains("Total time: "),
        "normal tail: {}",
        normal.1
    );
    assert!(
        normal.1.contains("Peak memory usage: "),
        "normal tail: {}",
        normal.1
    );
    assert!(
        !normal.1.contains("postcompile:"),
        "no postcompile stop on error: {}",
        normal.1
    );
    assert!(
        !check.1.contains("Total time:") && !check.1.contains("postcompile:"),
        "check keeps tail suppression: {}",
        check.1
    );
    let strip_tail = |s: &str| -> String {
        s.lines()
            .filter(|l| !l.starts_with("Total time:") && !l.starts_with("Peak memory"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(
        mask_ms(&strip_tail(&check.1)),
        mask_ms(&strip_tail(&normal.1)),
        "stdout parity modulo timings + error tail"
    );
    assert!(check.1.contains("Files: "), "check stdout: {}", check.1);
}

#[test]
fn benchmark_drive_error_emits_files_and_total() {
    // Java compile finally (`CompilerAPI.java:1671`) + Mxmlc finally
    // (`:455-456`): a driver failure still emits Files/total/memory,
    // never the postcompile stop.
    let dir = scratch("bench-drive-err");
    std::fs::write(
        dir.join("Bad.as"),
        "package { public class Bad extends nowhere.Ghost { public function Bad() {} } }\n",
    )
    .unwrap();
    let extra = vec!["-benchmark=true".to_string()];
    let (code, out, err) = compile(&dir, "Bad.as", &extra, false);
    assert_eq!(code, ExitCode::from(1), "stderr: {err}");
    assert!(out.contains("Files: "), "drive-error Files line:\n{out}");
    assert!(out.contains("Total time: "), "drive-error total:\n{out}");
    assert!(
        out.contains("Peak memory usage: "),
        "drive-error memory:\n{out}"
    );
    assert!(
        !out.contains("postcompile:"),
        "no postcompile stop on drive error:\n{out}"
    );
}

#[test]
fn benchmark_stage_error_emits_total_without_postcompile() {
    // Package-rule rejection happens at staging, before any load
    // mark; Java's finally still prints total/memory there.
    let dir = scratch("bench-stage-err");
    std::fs::write(
        dir.join("Solo.as"),
        "package wrong { public class Solo {} }\n",
    )
    .unwrap();
    let extra = vec!["-benchmark=true".to_string()];
    let (code, out, err) = compile(&dir, "Solo.as", &extra, false);
    assert_eq!(code, ExitCode::from(1), "stderr: {err}");
    assert!(out.contains("Total time: "), "stage-error total:\n{out}");
    assert!(
        !out.contains("postcompile:"),
        "no postcompile stop on stage error:\n{out}"
    );
}

//! Multi-error recovery at the CLI surface: the
//! cumulative `errorCount > 100` cap (`CompilerAPI.java:4851-4853`)
//! logs `Encountered too many errors!` on stdout for semantic
//! diagnostics too, not just pre-rendered syntax blocks — probed
//! against the reference binary (150 errors, exit 150, info line).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::cli_basic::run_to_string;

fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("mxmlc-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

/// Compile `file` (absolute) with the fixture config and no SDK flexlib.
fn compile(dir: &Path, file: &str) -> (u8, String, String) {
    let target = dir.join(file).to_string_lossy().into_owned();
    let args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
        target,
    ];
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

#[test]
fn semantic_burst_over_100_prints_too_many_errors() {
    let dir = scratch("sem-burst");
    let mut text = String::from("package {\npublic class Main {\npublic function f():void {\n");
    for index in 0..150 {
        let _ = writeln!(text, "undefined{index}();");
    }
    text.push_str("}\n}\n}\n");
    std::fs::write(dir.join("Main.as"), text).expect("write Main.as");
    let (code, out, err) = compile(&dir, "Main.as");
    // `run_to_string` maps every non-0/1 exit code to its `2` sentinel;
    // the reference exit for 150 errors is 150 (verified end-to-end
    // against the built binary, not this harness).
    assert_eq!(code, 2, "stderr head: {}", &err[..err.len().min(300)]);
    assert_eq!(
        err.matches("Error:").count(),
        150,
        "stderr head: {err:.300}"
    );
    assert!(
        out.contains("Encountered too many errors!"),
        "stdout was: {out}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Sibling-burst fixture: `Main` instantiates `count` sibling
/// classes, each failing semantic analysis with one undefined-call
/// error of its own — one recorded driver failure per unit, unlike
/// the single-unit burst above (one bundled failure).
fn sibling_burst(dir: &Path, count: usize, extra: &[&str]) -> (u8, String, String) {
    let mut main = String::from("package {\npublic class Main {\npublic function f():void {\n");
    for index in 0..count {
        let mut sibling = String::from("package {\npublic class S");
        sibling.push_str(&index.to_string());
        sibling.push_str(" {\npublic function g():void {\n");
        let _ = writeln!(sibling, "undefined{index}();");
        sibling.push_str("}\n}\n}\n");
        std::fs::write(dir.join(format!("S{index}.as")), sibling).expect("write sibling");
        let _ = writeln!(main, "var v{index} = new S{index}();");
    }
    main.push_str("}\n}\n}\n");
    std::fs::write(dir.join("Main.as"), main).expect("write Main.as");
    let target = dir.join("Main.as").to_string_lossy().into_owned();
    let source_path = format!("--source-path={}", dir.to_string_lossy());
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
        source_path,
    ];
    args.extend(extra.iter().map(std::string::ToString::to_string));
    args.push(target);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

#[test]
fn multi_unit_burst_over_100_surfaces_each_recorded_error() {
    // Default cap: the driver stops after error 101 (the reference
    // `tooManyErrors` bail), but every recorded error still prints
    // individually — never one collapsed `too many errors (N)` line —
    // and stdout says how to lift the cap.
    let dir = scratch("multi-burst");
    let (code, out, err) = sibling_burst(&dir, 105, &[]);
    assert_eq!(code, 2, "stderr head: {}", &err[..err.len().min(300)]);
    assert_eq!(
        err.matches("Error:").count(),
        101,
        "stderr head: {}",
        &err[..err.len().min(300)]
    );
    assert!(
        err.contains("undefined0"),
        "stderr head: {}",
        &err[..err.len().min(300)]
    );
    assert!(err.contains("undefined100"), "cap-boundary error missing");
    assert!(
        !err.contains("too many errors (101)"),
        "errors collapsed: {err:.300}"
    );
    assert!(
        out.contains("Encountered too many errors!"),
        "stdout was: {out}"
    );
    assert!(
        out.contains("Rerun with --max-errors=0 to report every error individually."),
        "stdout was: {out}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn multi_unit_burst_max_errors_zero_surfaces_all_without_collapsing() {
    // `--max-errors=0` lifts the cap: all 105 units are attempted,
    // all 105 errors print, and neither the info line nor the hint
    // appears (nothing was cut short).
    let dir = scratch("multi-burst-all");
    let (code, out, err) = sibling_burst(&dir, 105, &["--max-errors=0"]);
    assert_eq!(code, 2, "stderr head: {}", &err[..err.len().min(300)]);
    assert_eq!(
        err.matches("Error:").count(),
        105,
        "stderr head: {}",
        &err[..err.len().min(300)]
    );
    assert!(err.contains("undefined104"), "last sibling error missing");
    assert!(
        !out.contains("Encountered too many errors!"),
        "stdout was: {out}"
    );
    assert!(!out.contains("--max-errors"), "stdout was: {out}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn multi_unit_burst_under_cap_surfaces_each_settle_failure() {
    // Below the cap the batch settles with several recorded
    // failures: all of them print (previously only the first).
    let dir = scratch("multi-burst-small");
    let (code, out, err) = sibling_burst(&dir, 3, &[]);
    assert_eq!(code, 2, "stderr head: {}", &err[..err.len().min(300)]);
    assert_eq!(err.matches("Error:").count(), 3, "stderr was: {err}");
    for index in 0..3 {
        assert!(
            err.contains(&format!("undefined{index}")),
            "stderr was: {err}"
        );
    }
    assert!(
        !out.contains("Encountered too many errors!"),
        "stdout was: {out}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn multi_unit_burst_json_surfaces_each_error() {
    // Machine-readable mode inherits the per-error rendering: one
    // JSON record per sibling failure.
    let dir = scratch("multi-burst-json");
    let (code, out, err) = sibling_burst(&dir, 3, &["--diagnostics-format=json"]);
    assert_eq!(code, 2, "stderr was: {err}");
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    assert!(
        out.contains("\"schema\": \"flex-diagnostics/1\""),
        "stdout was: {out}"
    );
    assert_eq!(
        out.matches("\"severity\": \"error\"").count(),
        3,
        "stdout was: {out}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

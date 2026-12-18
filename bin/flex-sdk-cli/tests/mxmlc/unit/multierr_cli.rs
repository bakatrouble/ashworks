//! Multi-error recovery at the CLI surface (FLEX-7 slice 1): the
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
    let dir =
        std::env::temp_dir().join(format!("mxmlc-cli-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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

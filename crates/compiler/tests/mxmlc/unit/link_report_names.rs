//! Link-report local script names are the recorded source names
//! verbatim: a relative target compiled from its own directory
//! keeps its relative name in `<script name=…>` (no cwd
//! absolutization), through the public [`ash_compiler::mxmlc::cli::run`].

use std::path::PathBuf;

use super::cli_basic::run_to_string;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "mxmlc-linkreport-names-{name}-{n}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn fixture() -> PathBuf {
    golden_harness::corpus::manifest_dir()
        .join("tests/mxmlc")
        .join("fixtures")
        .join("minimal-flex-config.xml")
}

const TINY_AS: &str = "package {\npublic class TinyMain {\npublic function TinyMain() {}\n}\n}\n";

#[test]
fn relative_target_keeps_verbatim_name_in_link_report() {
    let dir = scratch("verbatim");
    std::fs::write(dir.join("TinyMain.as"), TINY_AS).expect("write TinyMain.as");
    let report = dir.join("link.xml");
    let output = dir.join("TinyMain.swf");
    let previous = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(&dir).expect("chdir scratch");
    let args = [
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
        format!("-link-report={}", report.display()),
        format!("-output={}", output.display()),
        "--use-network=false".to_string(),
        "TinyMain.as".to_string(),
    ];
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, _, err) = run_to_string(&refs);
    std::env::set_current_dir(&previous).expect("restore cwd");
    assert_eq!(code, 0, "compile failed: {err}");

    let xml = std::fs::read_to_string(&report).expect("link report written");
    assert!(
        xml.contains("<script name=\"TinyMain.as\""),
        "relative source name must stay verbatim:\n{xml}"
    );
    let absolutized = dir.join("TinyMain.as");
    assert!(
        !xml.contains(&format!("name=\"{}\"", absolutized.display())),
        "cwd-absolutized name must not appear:\n{xml}"
    );
}

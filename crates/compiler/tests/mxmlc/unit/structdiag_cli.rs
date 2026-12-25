//! Structured diagnostics (`--diagnostics-format`/`-output`): count
//! parity with text mode on multi-error fixtures, exit codes unchanged
//! in every format, and text mode byte-identical to the default. All
//! compiles go through the public [`ash_compiler::mxmlc::cli::run`] entry point.

use std::path::{Path, PathBuf};

use super::cli_basic::run_to_string;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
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

/// Compile `file` (absolute) with the fixture config and no SDK
/// flexlib plus `extra` flags.
fn compile(dir: &Path, file: &str, extra: &[&str]) -> (u8, String, String) {
    let target = dir.join(file).to_string_lossy().into_owned();
    let mut args: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        fixture().to_string_lossy().into_owned(),
    ];
    args.extend(extra.iter().map(ToString::to_string));
    args.push(target);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_to_string(&refs)
}

fn two_error_fixture(dir: &Path) {
    std::fs::write(
        dir.join("T.as"),
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    )
    .expect("write T.as");
}

fn error_line_count(text: &str) -> usize {
    text.lines().filter(|line| line.contains("Error:")).count()
}

#[test]
fn json_count_parity_with_text_on_multi_error_fixture() {
    let dir = scratch("struct-multi");
    two_error_fixture(&dir);
    let (text_code, _, text_err) = compile(&dir, "T.as", &[]);
    assert_eq!(text_code, 2, "stderr was: {text_err}");
    let text_errors = error_line_count(&text_err);
    assert_eq!(text_errors, 2, "stderr was: {text_err}");

    let out_path = dir.join("diag.json");
    let out_arg = out_path.to_string_lossy().into_owned();
    let format_arg = "--diagnostics-format=json";
    let output_arg = format!("--diagnostics-output={out_arg}");
    let (code, _, err) = compile(&dir, "T.as", &[format_arg, &output_arg]);
    assert_eq!(code, text_code, "exit code must not change");
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read diag.json");
    assert!(doc.contains("\"schema\": \"flex-diagnostics/1\""), "{doc}");
    let structured_errors = doc.matches("\"severity\": \"error\"").count();
    assert_eq!(structured_errors, text_errors, "count parity: {doc}");
    assert!(doc.contains("\"line\": 2"), "{doc}");
    assert!(doc.contains("\"line\": 3"), "{doc}");
    assert!(doc.contains("\"column\": 9"), "{doc}");
    assert!(
        doc.contains("\"message\": \"Definition a:B could not be found.\""),
        "{doc}"
    );
    assert!(
        doc.contains("\"message\": \"Definition c:D could not be found.\""),
        "{doc}"
    );
    // Typed semantic records overlay their text-parsed counterparts, so
    // the stable rule id reaches the structured document.
    assert_eq!(
        doc.matches("\"code\": \"unresolved-import\"").count(),
        2,
        "{doc}"
    );
}

#[test]
fn sarif_count_parity_and_exit_code() {
    let dir = scratch("struct-sarif");
    two_error_fixture(&dir);
    let out_path = dir.join("diag.sarif");
    let out_arg = out_path.to_string_lossy().into_owned();
    let output_arg = format!("--diagnostics-output={out_arg}");
    let (code, _, err) = compile(&dir, "T.as", &["--diagnostics-format=sarif", &output_arg]);
    assert_eq!(code, 2, "stderr was: {err}");
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read diag.sarif");
    assert!(
        doc.contains("\"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\""),
        "{doc}"
    );
    assert!(doc.contains("\"version\": \"2.1.0\""), "{doc}");
    assert!(doc.contains("\"name\": \"mxmlc\""), "{doc}");
    assert_eq!(doc.matches("\"level\": \"error\"").count(), 2, "{doc}");
    assert!(doc.contains("\"startLine\": 2"), "{doc}");
    assert!(doc.contains("\"startLine\": 3"), "{doc}");
    assert!(doc.contains("\"startColumn\": 9"), "{doc}");
    assert_eq!(
        doc.matches("\"ruleId\": \"unresolved-import\"").count(),
        2,
        "{doc}"
    );
    assert!(
        doc.contains("{\"id\": \"unresolved-import\", \"name\": \"unresolved-import\"}"),
        "{doc}"
    );
}

#[test]
fn structured_stdout_default_keeps_exit_code() {
    let dir = scratch("struct-stdout");
    two_error_fixture(&dir);
    let (code, out, err) = compile(&dir, "T.as", &["--diagnostics-format=json"]);
    assert_eq!(code, 2, "stderr was: {err}");
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    // The document lands on stdout after the usual Loading chatter.
    assert!(out.contains("Loading configuration file"), "{out}");
    assert!(out.contains("\"schema\": \"flex-diagnostics/1\""), "{out}");
    assert_eq!(out.matches("\"severity\": \"error\"").count(), 2, "{out}");
}

#[test]
fn warning_parity_and_clean_compile_empty_diagnostics() {
    let dir = scratch("struct-warn");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    std::fs::create_dir_all(dir.join("locale").join("en_US")).unwrap();
    let sub = dir
        .join("locale")
        .join("en_US")
        .to_string_lossy()
        .into_owned();
    let overlap = format!("-source-path+={sub}");
    let (text_code, _, text_err) = compile(&dir, "Solo.as", &[&overlap]);
    assert_eq!(text_code, 0, "stderr was: {text_err}");
    assert!(
        text_err.contains("Warning: Source path entry, '"),
        "{text_err}"
    );

    let out_path = dir.join("warn.json");
    let out_arg = out_path.to_string_lossy().into_owned();
    let output_arg = format!("--diagnostics-output={out_arg}");
    let (code, _, err) = compile(
        &dir,
        "Solo.as",
        &[&overlap, "--diagnostics-format=json", &output_arg],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    assert!(!err.contains("Warning:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read warn.json");
    assert_eq!(doc.matches("\"severity\": \"warning\"").count(), 1, "{doc}");
    assert!(
        doc.contains("is a subdirectory of source path entry"),
        "{doc}"
    );
    // The overlap warning is a bare `Warning:` line: no file/line, and it
    // carries its typed family code through the overlay.
    assert!(doc.contains("\"file\": null"), "{doc}");
    assert!(doc.contains("\"line\": null"), "{doc}");
    assert!(doc.contains("\"code\": \"config\""), "{doc}");

    // Clean compile: empty diagnostics array, exit 0.
    let clean_path = dir.join("clean.json");
    let clean_arg = clean_path.to_string_lossy().into_owned();
    let clean_output = format!("--diagnostics-output={clean_arg}");
    let (code, _, err) = compile(
        &dir,
        "Solo.as",
        &["--diagnostics-format=json", &clean_output],
    );
    assert_eq!(code, 0, "stderr was: {err}");
    let doc = std::fs::read_to_string(&clean_path).expect("read clean.json");
    assert!(doc.contains("\"diagnostics\": []"), "{doc}");
}

#[test]
fn mxml_parse_error_structured_json_and_sarif_carry_code() {
    let dir = scratch("struct-mxml-parse");
    std::fs::write(
        dir.join("Main.mxml"),
        "junk before the root\n<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"/>\n",
    )
    .expect("write Main.mxml");
    let (text_code, _, text_err) = compile(&dir, "Main.mxml", &[]);
    assert_eq!(text_code, 1, "stderr was: {text_err}");
    assert!(
        text_err.contains("(1): col: 1 Error: Content is not allowed in prolog."),
        "{text_err}"
    );
    assert!(text_err.contains("junk before the root"), "{text_err}");

    let out_path = dir.join("mxml.json");
    let out_arg = out_path.to_string_lossy().into_owned();
    let output_arg = format!("--diagnostics-output={out_arg}");
    let (code, _, err) = compile(
        &dir,
        "Main.mxml",
        &["--diagnostics-format=json", &output_arg],
    );
    assert_eq!(code, text_code, "stderr was: {err}");
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read mxml.json");
    assert!(doc.contains("\"severity\": \"error\""), "{doc}");
    assert!(
        doc.contains("\"message\": \"Content is not allowed in prolog.\""),
        "{doc}"
    );
    assert!(doc.contains("\"line\": 1"), "{doc}");
    assert!(doc.contains("\"column\": 1"), "{doc}");
    assert!(doc.contains("\"code\": \"mxml-parse\""), "{doc}");

    let sarif_path = dir.join("mxml.sarif");
    let sarif_arg = sarif_path.to_string_lossy().into_owned();
    let output_arg = format!("--diagnostics-output={sarif_arg}");
    let (code, _, err) = compile(
        &dir,
        "Main.mxml",
        &["--diagnostics-format=sarif", &output_arg],
    );
    assert_eq!(code, text_code, "stderr was: {err}");
    let doc = std::fs::read_to_string(&sarif_path).expect("read mxml.sarif");
    assert!(doc.contains("\"ruleId\": \"mxml-parse\""), "{doc}");
    assert!(
        doc.contains("{\"id\": \"mxml-parse\", \"name\": \"mxml-parse\"}"),
        "{doc}"
    );
}

#[test]
fn unpositioned_error_without_file() {
    let dir = scratch("struct-unpos");
    std::fs::write(dir.join("Nope.txt"), "hello\n").expect("write Nope.txt");
    let (text_code, _, text_err) = compile(&dir, "Nope.txt", &[]);
    assert_eq!(text_code, 1, "stderr was: {text_err}");
    assert!(
        text_err.contains("Error: Unsupported file type:"),
        "{text_err}"
    );

    let out_path = dir.join("unpos.json");
    let out_arg = out_path.to_string_lossy().into_owned();
    let output_arg = format!("--diagnostics-output={out_arg}");
    let (code, _, err) = compile(
        &dir,
        "Nope.txt",
        &["--diagnostics-format=json", &output_arg],
    );
    assert_eq!(code, 1, "stderr was: {err}");
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read unpos.json");
    assert!(
        doc.contains("\"message\": \"Unsupported file type:"),
        "{doc}"
    );
    assert!(doc.contains("\"file\": null"), "{doc}");
    assert!(doc.contains("\"line\": null"), "{doc}");
}

#[test]
fn swc_load_error_structured_json_and_sarif_carry_code() {
    let dir = scratch("struct-swc");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    std::fs::write(
        dir.join("bad.swc"),
        "this is not a zip file at all, just text ".repeat(4),
    )
    .unwrap();
    let swc = dir.join("bad.swc").to_string_lossy().into_owned();
    let lib_arg = format!("-compiler.library-path+={swc}");
    let (text_code, _, text_err) = compile(&dir, "Solo.as", &[&lib_arg]);
    assert_eq!(text_code, 1, "stderr was: {text_err}");
    assert!(
        text_err.contains("Error: unable to load SWC bad.swc"),
        "{text_err}"
    );

    let out_path = dir.join("swc.json");
    let out_arg = out_path.to_string_lossy().into_owned();
    let output_arg = format!("--diagnostics-output={out_arg}");
    let (code, _, err) = compile(
        &dir,
        "Solo.as",
        &[&lib_arg, "--diagnostics-format=json", &output_arg],
    );
    assert_eq!(code, text_code, "stderr was: {err}");
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read swc.json");
    assert!(doc.contains("\"code\": \"config\""), "{doc}");
    assert!(doc.contains("unable to load SWC bad.swc"), "{doc}");

    let sarif_path = dir.join("swc.sarif");
    let sarif_arg = sarif_path.to_string_lossy().into_owned();
    let output_arg = format!("--diagnostics-output={sarif_arg}");
    let (code, _, err) = compile(
        &dir,
        "Solo.as",
        &[&lib_arg, "--diagnostics-format=sarif", &output_arg],
    );
    assert_eq!(code, text_code, "stderr was: {err}");
    let doc = std::fs::read_to_string(&sarif_path).expect("read swc.sarif");
    assert!(doc.contains("\"ruleId\": \"config\""), "{doc}");
}

#[test]
fn explicit_text_format_is_byte_identical_to_default() {
    let dir = scratch("struct-text");
    two_error_fixture(&dir);
    let (code_default, out_default, err_default) = compile(&dir, "T.as", &[]);
    let (code_text, out_text, err_text) = compile(&dir, "T.as", &["--diagnostics-format=text"]);
    assert_eq!(code_default, 2);
    assert_eq!(code_text, code_default);
    assert_eq!(err_text, err_default, "text stderr must be unchanged");
    assert_eq!(out_text, out_default, "text stdout must be unchanged");
}

//! Structured diagnostics for `compc` (shared `--diagnostics-format`
//! seam with `mxmlc`): records, exit code and text parity.

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::{TargetKind, compile_argv};
use std::process::ExitCode;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

fn run(args: &[String]) -> (ExitCode, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = ash_compiler::compc::run(args, &mut out, &mut err);
    (code, out, err)
}

fn scratch(name: &str) -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("compc-unit-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

#[test]
fn missing_output_error_is_structured_with_same_exit_code() {
    let dir = scratch("structdiag");
    let flexlib = dir.join("frameworks");
    std::fs::create_dir_all(&flexlib).expect("flexlib dir");
    let base: Vec<String> = vec![
        format!("--flexlib={}", flexlib.display()),
        "-include-classes=com.acme.Foo".to_string(),
    ];

    // Text mode (default): one `Error:` line, exit 1.
    let (code, _, err) = run(&base);
    assert_eq!(code, ExitCode::from(1));
    assert!(
        err.contains("Error: configuration variable 'output' was not set"),
        "stderr was: {err}"
    );

    // Structured mode: same exit code, no text on stderr, one record.
    let out_path = dir.join("diag.json");
    let mut args = base.clone();
    args.push("--diagnostics-format=json".to_string());
    args.push(format!("--diagnostics-output={}", out_path.display()));
    let (code, _, err) = run(&args);
    assert_eq!(code, ExitCode::from(1));
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read diag.json");
    assert!(doc.contains("\"schema\": \"flex-diagnostics/1\""), "{doc}");
    assert!(doc.contains("\"name\": \"compc\""), "{doc}");
    assert_eq!(doc.matches("\"severity\": \"error\"").count(), 1, "{doc}");
    assert!(
        doc.contains("\"message\": \"configuration variable 'output' was not set\""),
        "{doc}"
    );
    assert!(doc.contains("\"file\": null"), "{doc}");
    assert!(doc.contains("\"code\": \"config\""), "{doc}");
}

#[test]
fn parse_error_record_survives_facade() {
    let err = compile_argv(&["--definitely-unknown".to_string()], TargetKind::Library)
        .expect_err("unknown compc flag must fail");
    let record = &err.records()[0];
    assert_eq!(record.file.as_deref(), Some("command line"));
    assert_eq!(record.code.as_deref(), Some("usage"));
    assert!(
        record
            .message
            .contains("unknown configuration variable 'definitely-unknown'"),
        "{record:?}"
    );
}

#[test]
fn config_and_library_errors_carry_structured_codes() {
    let dir = scratch("structdiag-lib");
    let flexlib = dir.join("frameworks");
    std::fs::create_dir_all(&flexlib).expect("flexlib dir");
    let missing_src = dir.join("missing-src");
    let out_path = dir.join("config.json");
    let mut args = vec![
        format!("--flexlib={}", flexlib.display()),
        format!("--source-path={}", missing_src.display()),
        "-include-classes=com.acme.Foo".to_string(),
        format!("--output={}", dir.join("out.swc").display()),
        "--diagnostics-format=json".to_string(),
        format!("--diagnostics-output={}", out_path.display()),
    ];
    let (code, _, err) = run(&args);
    assert_eq!(code, ExitCode::from(1));
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read config.json");
    assert!(
        doc.contains("\"message\": \"unable to open '") && doc.contains("\"code\": \"config\""),
        "{doc}"
    );
    assert!(
        doc.contains("\"severity\": \"warning\"")
            && doc.contains("default config '")
            && doc.contains("using baked-in defaults"),
        "{doc}"
    );

    // Library root failure: missing class surfaces with missing-source.
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("src dir");
    let out_path = dir.join("lib.json");
    args = vec![
        format!("--flexlib={}", flexlib.display()),
        format!("--source-path={}", src.display()),
        "-include-classes=com.acme.Missing".to_string(),
        format!("--output={}", dir.join("out.swc").display()),
        "--diagnostics-format=json".to_string(),
        format!("--diagnostics-output={}", out_path.display()),
    ];
    let (code, _, err) = run(&args);
    assert_eq!(code, ExitCode::from(1));
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read lib.json");
    assert!(
        doc.contains("\"message\": \"could not find source for class com.acme:Missing.\""),
        "{doc}"
    );
    assert!(doc.contains("\"code\": \"missing-source\""), "{doc}");

    // Library build failure (unparseable root source) carries validation.
    std::fs::create_dir_all(src.join("com/acme")).expect("pkg dir");
    std::fs::write(
        src.join("com/acme/Broken.as"),
        "package com.acme { public class Broken { this is not valid } }",
    )
    .expect("write broken source");
    let out_path = dir.join("build.json");
    args = vec![
        format!("--flexlib={}", flexlib.display()),
        format!("--source-path={}", src.display()),
        "-include-classes=com.acme.Broken".to_string(),
        format!("--output={}", dir.join("out.swc").display()),
        "--diagnostics-format=json".to_string(),
        format!("--diagnostics-output={}", out_path.display()),
    ];
    let (code, _, err) = run(&args);
    assert_eq!(code, ExitCode::from(1));
    assert!(!err.contains("Error:"), "structured stderr was: {err}");
    let doc = std::fs::read_to_string(&out_path).expect("read build.json");
    assert!(doc.contains("\"code\": \"validation\""), "{doc}");
    assert!(doc.contains("Broken.as"), "{doc}");
}

#[test]
fn diagnostics_flags_parse() {
    let parsed = CompcInvocation::parse(&[
        "-diagnostics-format=sarif".to_string(),
        "-diagnostics-output=out.sarif".to_string(),
        "-output=out.swc".to_string(),
    ])
    .expect("parse diagnostics flags");
    assert_eq!(parsed.diagnostics_format.as_deref(), Some("sarif"));
    assert_eq!(parsed.diagnostics_output.as_deref(), Some("out.sarif"));
}

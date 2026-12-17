//! Facade end-to-end tests: typed `compile` and the `compile_argv`
//! seam against hermetic minimal fixtures (empty frameworks dir +
//! the minimal flex-config subset the mxmlc check-mode tests use).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use flex_compiler::{Project, Severity, TargetKind, compile, compile_argv};

const MINIMAL_CONFIG: &str = r#"<?xml version="1.0"?>
<!-- Minimal facade-test fixture: covered-subset slice of frameworks/flex-config.xml. -->
<flex-config>
   <target-player>27.0</target-player>
   <swf-version>38</swf-version>
   <compiler>
      <accessible>true</accessible>
      <strict>true</strict>
      <omit-trace-statements>true</omit-trace-statements>
      <locale>
         <locale-element>en_US</locale-element>
      </locale>
      <library-path>
         <path-element>libs</path-element>
         <path-element>${flexlib}/libs/playerglobal.swc</path-element>
      </library-path>
   </compiler>
</flex-config>
"#;

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("flex-compiler-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("frameworks")).expect("create scratch dir");
    std::fs::write(dir.join("minimal.xml"), MINIMAL_CONFIG).expect("write minimal config");
    dir
}

fn app_project(dir: &Path, main: &str) -> Project {
    let mut project = Project::application(dir.join(main));
    project.flexlib = Some(dir.join("frameworks"));
    project.load_config = vec![dir.join("minimal.xml")];
    project
}

fn assert_swf(bytes: &[u8]) {
    assert!(!bytes.is_empty(), "expected non-empty SWF bytes");
    let signature = std::str::from_utf8(&bytes[..3]).unwrap_or("");
    assert!(
        matches!(signature, "FSW" | "CWS" | "ZWS"),
        "expected SWF signature, got {signature:?}"
    );
}

#[test]
fn application_compiles_end_to_end_via_facade() {
    let dir = scratch("app-ok");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let out = dir.join("out.swf");
    let mut project = app_project(&dir, "Solo.as");
    project.output = Some(out.clone());

    let output = compile(&project).expect("typed compile succeeds");
    assert_swf(&output.bytes);
    assert_eq!(output.output_path.as_deref(), Some(out.as_path()));
    assert_eq!(std::fs::read(&out).unwrap(), output.bytes);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity == Severity::Warning),
        "diagnostics on Ok must be warnings only: {:?}",
        output.diagnostics
    );
    assert!(
        output.stdout.contains("out.swf"),
        "stdout: {}",
        output.stdout
    );
    assert!(!output.check_only);
}

#[test]
fn application_derived_output_when_unset() {
    let dir = scratch("app-derived");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let project = app_project(&dir, "Solo.as");
    let output = compile(&project).expect("derived-output compile succeeds");
    assert_eq!(
        output.output_path.as_deref(),
        Some(dir.join("Solo.swf").as_path())
    );
    assert_swf(&output.bytes);
}

#[test]
fn application_errors_return_real_diagnostics() {
    let dir = scratch("app-err");
    std::fs::write(
        dir.join("T.as"),
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    )
    .unwrap();
    let mut project = app_project(&dir, "T.as");
    project.output = Some(dir.join("out.swf"));

    let err = compile(&project).expect_err("two missing imports must fail");
    // Pins numeric exit recovery: the reference rule exit == Error count.
    assert_eq!(err.exit_code(), 2, "stderr: {}", err.stderr());
    assert_eq!(err.error_count(), 2);
    assert_eq!(err.records().len(), 2);
    assert!(err.has_errors());
    for record in err.records() {
        assert_eq!(record.severity, Severity::Error);
        let file = record.file.as_deref().unwrap_or("");
        assert!(file.ends_with("T.as"), "record file was {file:?}");
    }
    assert!(err.stderr().contains("Error:"), "stderr: {}", err.stderr());
    assert!(!dir.join("out.swf").exists(), "failed compile wrote output");
}

#[test]
fn missing_source_is_a_diagnostic_not_a_panic() {
    let dir = scratch("app-missing");
    let project = app_project(&dir, "Missing.as");
    let err = compile(&project).expect_err("missing source must fail");
    assert_eq!(err.exit_code(), 1, "stderr: {}", err.stderr());
    assert!(
        err.records()
            .iter()
            .any(|r| r.message.contains("cannot read")),
        "records: {:?}",
        err.records()
    );
}

#[test]
fn check_only_runs_full_diagnostics_without_writes() {
    let dir = scratch("app-check");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let out = dir.join("out.swf");
    let mut project = app_project(&dir, "Solo.as");
    project.output = Some(out.clone());
    project.check_only = true;

    let output = compile(&project).expect("check-only compile succeeds");
    assert!(output.check_only);
    assert!(output.bytes.is_empty(), "check mode must not return bytes");
    assert_eq!(output.output_path.as_deref(), Some(out.as_path()));
    assert!(!out.exists(), "check mode wrote the output");

    std::fs::write(
        dir.join("T.as"),
        "package {\nimport a.B;\npublic class T {}\n}\n",
    )
    .unwrap();
    let mut bad = app_project(&dir, "T.as");
    bad.check_only = true;
    let err = compile(&bad).expect_err("check-only still reports errors");
    assert_eq!(err.exit_code(), 1, "stderr: {}", err.stderr());
}

#[test]
fn structurally_invalid_project_is_rejected_before_compile() {
    let dir = scratch("app-invalid");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let mut project = app_project(&dir, "Solo.as");
    project.include_classes = vec!["Solo".to_string()];
    let err = compile(&project).expect_err("library-only field on application must fail");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(err.records().len(), 1);
    assert_eq!(
        err.records()[0].code.as_deref(),
        Some(flex_compiler::INVALID_PROJECT_CODE)
    );
    assert!(
        !dir.join("Solo.swf").exists(),
        "validation failure still compiled"
    );
}

#[test]
fn library_compiles_via_facade() {
    let dir = scratch("lib-ok");
    let flexlib = dir.join("flexlib");
    std::fs::create_dir_all(flexlib.join("libs")).unwrap();
    std::fs::write(
        flexlib.join("flex-config.xml"),
        "<flex-config><compiler><strict>true</strict></compiler></flex-config>",
    )
    .unwrap();
    let src = dir.join("src");
    std::fs::create_dir_all(src.join("com/acme")).unwrap();
    std::fs::write(
        src.join("com/acme/Base.as"),
        "package com.acme { public class Base { public function Base() {} \
         public function value():int { return 1; } } }\n",
    )
    .unwrap();
    let out = dir.join("lib.swc");
    let mut project = Project::library();
    project.flexlib = Some(flexlib);
    project.source_path = vec![src];
    project.include_classes = vec!["com.acme.Base".to_string()];
    project.output = Some(out.clone());

    let output = compile(&project).expect("library compile succeeds");
    assert!(!output.bytes.is_empty(), "expected SWC archive bytes");
    // ZIP local-file signature: a .swc is a zip archive.
    assert_eq!(&output.bytes[..4], b"PK\x03\x04");
    assert_eq!(std::fs::read(&out).unwrap(), output.bytes);
    assert_eq!(output.output_path.as_deref(), Some(out.as_path()));
}

#[test]
fn compile_argv_seam_matches_typed_path() {
    let dir = scratch("argv-ok");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let out = dir.join("argv.swf");
    let argv: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        dir.join("minimal.xml").to_string_lossy().into_owned(),
        format!("--output={}", out.display()),
        dir.join("Solo.as").to_string_lossy().into_owned(),
    ];
    let output = compile_argv(&argv, TargetKind::Application).expect("argv compile succeeds");
    assert_swf(&output.bytes);
    assert_eq!(output.output_path.as_deref(), Some(out.as_path()));

    std::fs::write(
        dir.join("T.as"),
        "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n",
    )
    .unwrap();
    let bad_argv: Vec<String> = vec![
        "--flexlib".to_string(),
        dir.join("frameworks").to_string_lossy().into_owned(),
        "--load-config".to_string(),
        dir.join("minimal.xml").to_string_lossy().into_owned(),
        dir.join("T.as").to_string_lossy().into_owned(),
    ];
    let err =
        compile_argv(&bad_argv, TargetKind::Application).expect_err("argv errors must surface");
    assert_eq!(err.exit_code(), 2, "stderr: {}", err.stderr());
    assert_eq!(err.error_count(), 2);
}

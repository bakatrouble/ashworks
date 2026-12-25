//! Producer records for the CLI, project/config, SWC staging and compc
//! families: records are built at the producer and survive to the facade.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ash_compiler::{Severity, TargetKind, compile_argv};

const MINIMAL_CONFIG: &str = r#"<?xml version="1.0"?>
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
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "flex-compiler-prodrec-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("frameworks")).expect("create scratch dir");
    std::fs::write(dir.join("minimal.xml"), MINIMAL_CONFIG).expect("write minimal config");
    dir
}

fn base_argv(dir: &Path, main: &str) -> Vec<String> {
    vec![
        format!("--flexlib={}", dir.join("frameworks").display()),
        format!("--load-config={}", dir.join("minimal.xml").display()),
        format!("--output={}", dir.join("out.swf").display()),
        dir.join(main).to_string_lossy().into_owned(),
    ]
}

#[test]
fn cli_usage_and_config_errors_carry_typed_records() {
    let err = compile_argv(
        &["--definitely-unknown".to_string()],
        TargetKind::Application,
    )
    .expect_err("unknown flag must fail");
    let record = &err.records()[0];
    assert_eq!(record.severity, Severity::Error);
    assert_eq!(record.file.as_deref(), Some("command line"));
    assert_eq!(record.code.as_deref(), Some("usage"));
    assert!(
        record
            .message
            .contains("unknown configuration variable 'definitely-unknown'"),
        "{record:?}"
    );

    let dir = scratch("config-missing");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let argv = vec![
        format!("--flexlib={}", dir.join("frameworks").display()),
        format!(
            "--load-config={}",
            dir.join("missing.xml").to_string_lossy()
        ),
        dir.join("Solo.as").to_string_lossy().into_owned(),
    ];
    let err = compile_argv(&argv, TargetKind::Application)
        .expect_err("missing explicit config must fail");
    let record = err
        .records()
        .iter()
        .find(|record| record.message.contains("unable to open"))
        .expect("layer config-open record");
    assert_eq!(record.file.as_deref(), Some("command line"));
    assert_eq!(record.code.as_deref(), Some("config"));
    assert_eq!(record.severity, Severity::Error);
}

#[test]
fn cli_warning_carries_typed_record() {
    let dir = scratch("cli-warning");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let mut argv = base_argv(&dir, "Solo.as");
    argv.push("--compiler.fonts.flash-type=true".to_string());
    let output = compile_argv(&argv, TargetKind::Application).expect("compile succeeds");
    let record = output
        .diagnostics
        .iter()
        .find(|record| record.message.contains("flash-type"))
        .expect("flash-type warning record");
    assert_eq!(record.severity, Severity::Warning);
    assert_eq!(record.code.as_deref(), Some("config"));
    assert!(
        output
            .stderr
            .contains("Warning: 'compiler.fonts.flash-type' has been deprecated"),
        "stderr: {}",
        output.stderr
    );
}

#[test]
fn project_open_and_parse_errors_carry_typed_records() {
    let dir = scratch("project");
    let missing = dir.join("missing.toml");
    let err = compile_argv(
        &[format!("--project={}", missing.display())],
        TargetKind::Application,
    )
    .expect_err("missing project file must fail");
    let record = &err.records()[0];
    assert_eq!(record.file.as_deref(), Some("command line"));
    assert_eq!(record.code.as_deref(), Some("config"));
    assert!(record.message.contains("unable to open"), "{record:?}");

    let bad = dir.join("bad.toml");
    std::fs::write(&bad, "[project]\nname = [\n").unwrap();
    let err = compile_argv(
        &[format!("--project={}", bad.display())],
        TargetKind::Application,
    )
    .expect_err("invalid project file must fail");
    let record = &err.records()[0];
    assert_eq!(record.code.as_deref(), Some("config"));
    assert!(
        record
            .file
            .as_deref()
            .is_some_and(|f| f.ends_with("bad.toml")),
        "{record:?}"
    );
    assert!(record.line.is_some(), "TOML parse error line: {record:?}");
}

#[test]
fn swc_load_failures_carry_typed_records() {
    let dir = scratch("swc");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    std::fs::write(
        dir.join("bad.swc"),
        "this is not a zip file at all, just text ".repeat(4),
    )
    .unwrap();
    let swc = dir.join("bad.swc").to_string_lossy().into_owned();
    let mut argv = base_argv(&dir, "Solo.as");
    argv.push(format!("-compiler.library-path+={swc}"));
    let err = compile_argv(&argv, TargetKind::Application).expect_err("corrupt SWC must fail");
    let record = err
        .records()
        .iter()
        .find(|record| record.message.contains("unable to load SWC bad.swc"))
        .expect("SWC load record");
    assert_eq!(record.severity, Severity::Error);
    assert_eq!(record.file, None);
    assert_eq!(record.code.as_deref(), Some("config"));
    assert!(
        err.stderr().contains("Error: unable to load SWC bad.swc"),
        "stderr: {}",
        err.stderr()
    );
}

#[test]
fn compc_parse_and_config_errors_carry_typed_records() {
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

    let dir = scratch("compc-config");
    let missing = dir.join("no-such-source");
    let argv = vec![
        format!("--flexlib={}", dir.join("frameworks").display()),
        format!("--source-path={}", missing.display()),
        "--include-classes=com.acme.Missing".to_string(),
        format!("--output={}", dir.join("lib.swc").display()),
    ];
    let err = compile_argv(&argv, TargetKind::Library).expect_err("missing source path");
    let record = err
        .records()
        .iter()
        .find(|record| record.message.contains("unable to open"))
        .expect("compc source-path record");
    assert_eq!(record.file.as_deref(), Some("command line"));
    assert_eq!(record.code.as_deref(), Some("config"));
}

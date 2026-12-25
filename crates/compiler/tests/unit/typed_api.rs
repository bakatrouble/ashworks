//! Typed-API equivalence tests: `compile_typed`
//! matches the argv and `Project` paths on hermetic fixtures
//! (exit code, diagnostics, captured text, output bytes).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use ash_compiler::{
    ArtifactKind, CompileRequest, Project, Severity, TargetKind, compile, compile_argv,
    compile_typed,
};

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
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "flex-compiler-typed-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("frameworks")).expect("create scratch dir");
    std::fs::write(dir.join("minimal.xml"), MINIMAL_CONFIG).expect("write minimal config");
    dir
}

fn app_args(dir: &Path, main: &str, out: &Path) -> MxmlcArgs {
    let mut args = MxmlcArgs::default();
    args.tokens.flexlib = Some(dir.join("frameworks").to_string_lossy().into_owned());
    args.invocation.load_config = vec![dir.join("minimal.xml").to_string_lossy().into_owned()];
    args.output.output = Some(out.to_string_lossy().into_owned());
    args.file_specs = vec![dir.join(main).to_string_lossy().into_owned()];
    args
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
fn typed_application_matches_argv_and_project_paths() {
    let dir = scratch("app-eq");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let typed_out = dir.join("typed.swf");
    let argv_out = dir.join("argv.swf");
    let project_out = dir.join("project.swf");

    let typed = compile_typed(&CompileRequest::application(app_args(
        &dir, "Solo.as", &typed_out,
    )))
    .expect("typed compile succeeds");
    assert_eq!(typed.artifacts.len(), 1);
    assert_eq!(typed.artifacts[0].kind, ArtifactKind::Swf);
    assert_eq!(
        typed.artifacts[0].path.as_deref(),
        Some(typed_out.as_path())
    );
    assert_swf(&typed.artifacts[0].bytes);
    assert!(
        !typed_out.exists(),
        "typed compile must not write the output to disk"
    );
    assert_eq!(typed.exit_code, 0);
    assert!(!typed.check_only);

    let argv: Vec<String> = vec![
        format!("--flexlib={}", dir.join("frameworks").display()),
        format!("--load-config={}", dir.join("minimal.xml").display()),
        format!("--output={}", argv_out.display()),
        dir.join("Solo.as").to_string_lossy().into_owned(),
    ];
    let via_argv = compile_argv(&argv, TargetKind::Application).expect("argv compile succeeds");
    assert_eq!(
        via_argv.bytes, typed.artifacts[0].bytes,
        "SWF bytes must match"
    );
    assert_eq!(via_argv.diagnostics, typed.diagnostics);
    // Captured text differs only by the output path spelling.
    assert_eq!(
        via_argv.stdout.replace("argv.swf", "typed.swf"),
        typed.stdout
    );
    assert_eq!(via_argv.stderr, typed.stderr);

    let mut project = Project::application(dir.join("Solo.as"));
    project.flexlib = Some(dir.join("frameworks"));
    project.load_config = vec![dir.join("minimal.xml")];
    project.output = Some(project_out.clone());
    let via_project = compile(&project).expect("project compile succeeds");
    assert_eq!(via_project.bytes, typed.artifacts[0].bytes);
    assert_eq!(via_project.diagnostics, typed.diagnostics);
}

#[test]
fn typed_library_matches_argv_path() {
    let dir = scratch("lib-eq");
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

    let args = CompcInvocation {
        flexlib: Some(flexlib.to_string_lossy().into_owned()),
        source_path: vec![src.to_string_lossy().into_owned()],
        include_classes: vec!["com.acme.Base".to_string()],
        output: Some(dir.join("lib.swc").to_string_lossy().into_owned()),
        ..CompcInvocation::default()
    };
    let typed = compile_typed(&CompileRequest::library(args)).expect("typed library succeeds");
    assert_eq!(typed.artifacts.len(), 1);
    assert_eq!(typed.artifacts[0].kind, ArtifactKind::Swc);
    assert_eq!(&typed.artifacts[0].bytes[..4], b"PK\x03\x04");
    assert!(
        !dir.join("lib.swc").exists(),
        "typed library compile must not write the output to disk"
    );

    let legacy_argv: Vec<String> = vec![
        format!("--flexlib={}", flexlib.display()),
        format!("--source-path={}", src.display()),
        "-include-classes=com.acme.Base".to_string(),
        format!("-output={}", dir.join("lib2.swc").display()),
    ];
    let via_argv =
        compile_argv(&legacy_argv, TargetKind::Library).expect("argv library compile succeeds");
    assert_eq!(&via_argv.bytes[..4], b"PK\x03\x04");
    assert_eq!(via_argv.diagnostics, typed.diagnostics);
}

#[test]
fn typed_check_only_reports_path_without_writes() {
    let dir = scratch("app-check");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let out = dir.join("out.swf");
    let mut args = app_args(&dir, "Solo.as", &out);
    args.diagnostics_extras.check = Some(true);
    let result =
        compile_typed(&CompileRequest::application(args)).expect("check-only compile succeeds");
    assert!(result.check_only);
    assert_eq!(result.artifacts.len(), 1);
    assert_eq!(result.artifacts[0].path.as_deref(), Some(out.as_path()));
    assert!(result.artifacts[0].bytes.is_empty());
    assert!(!out.exists(), "check mode wrote the output");
}

#[test]
fn typed_watch_and_version_are_rejected_with_codes() {
    let dir = scratch("app-watch");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let mut watch = app_args(&dir, "Solo.as", &dir.join("out.swf"));
    watch.diagnostics_extras.watch = Some(true);
    let err = compile_typed(&CompileRequest::application(watch))
        .expect_err("watch must be rejected typed");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        err.records()[0].code.as_deref(),
        Some(ash_compiler::INVALID_REQUEST_CODE)
    );

    let mut version = app_args(&dir, "Solo.as", &dir.join("out.swf"));
    version.invocation.version = true;
    let err = compile_typed(&CompileRequest::application(version))
        .expect_err("version exit must be rejected typed");
    assert_eq!(
        err.records()[0].code.as_deref(),
        Some(ash_compiler::INVALID_REQUEST_CODE)
    );
    assert!(err.records().iter().all(|r| r.severity == Severity::Error));
}

#[test]
fn typed_bad_define_matches_argv_parse_error() {
    let dir = scratch("app-define");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let mut args = app_args(&dir, "Solo.as", &dir.join("out.swf"));
    args.compiler.define = vec!["BROKEN".to_string()];
    let typed_err = compile_typed(&CompileRequest::application(args))
        .expect_err("one-part define must fail like the argv parse");
    assert_eq!(typed_err.exit_code(), 1);
    assert!(
        typed_err.stderr().contains("expected 2 argument(s), got 1"),
        "stderr: {}",
        typed_err.stderr()
    );

    let legacy_argv: Vec<String> = vec![
        format!("--flexlib={}", dir.join("frameworks").display()),
        "--compiler.define=BROKEN".to_string(),
        dir.join("Solo.as").to_string_lossy().into_owned(),
    ];
    let argv_err =
        compile_argv(&legacy_argv, TargetKind::Application).expect_err("argv define must fail");
    assert_eq!(argv_err.exit_code(), typed_err.exit_code());
    assert_eq!(argv_err.stderr(), typed_err.stderr());
    assert_eq!(argv_err.stdout(), typed_err.stdout());
    assert_eq!(argv_err.records(), typed_err.records());
}

#[test]
fn overlay_target_text_replaces_disk_content() {
    let dir = scratch("overlay-target");
    let clean = "package { public class Solo {} }\n";
    std::fs::write(dir.join("Solo.as"), clean).unwrap();
    let mut args = app_args(&dir, "Solo.as", &dir.join("out.swf"));
    args.diagnostics_extras.check = Some(true);
    // Disk text compiles clean in check mode.
    compile_typed(&CompileRequest::application(args.clone())).expect("clean disk text compiles");
    // The overlay (unsaved buffer) carries an unresolved import:
    // the same compile must now fail on the buffer text.
    let mut req = CompileRequest::application(args);
    req.source_overlays = vec![(
        dir.join("Solo.as"),
        "package { import no.such.Thing; public class Solo {} }\n".to_string(),
    )];
    let err = compile_typed(&req).expect_err("overlaid buffer must fail the check");
    assert_eq!(err.exit_code(), 1);
    assert!(
        err.stderr().contains("could not be found"),
        "stderr: {}",
        err.stderr()
    );
    // Disk text is untouched by the overlay compile.
    assert_eq!(std::fs::read_to_string(dir.join("Solo.as")).unwrap(), clean);
}

#[test]
fn overlay_dependency_text_replaces_disk_content() {
    let dir = scratch("overlay-dep");
    let src = dir.join("src");
    std::fs::create_dir_all(src.join("com/acme")).unwrap();
    std::fs::write(
        src.join("com/acme/Helper.as"),
        "package com.acme { public class Helper { this is not valid } }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Main.as"),
        "package { import com.acme.Helper; public class Main { public var h: Helper; } }\n",
    )
    .unwrap();
    let mut args = app_args(&dir, "Main.as", &dir.join("out.swf"));
    args.diagnostics_extras.check = Some(true);
    args.paths.source_path = vec![src.to_string_lossy().into_owned()];
    // Broken on-disk dependency fails the check.
    let err = compile_typed(&CompileRequest::application(args.clone()))
        .expect_err("broken disk dependency must fail");
    assert_eq!(err.exit_code(), 1);
    // The fixed buffer (never saved) makes the same check pass.
    let mut req = CompileRequest::application(args);
    req.source_overlays = vec![(
        src.join("com/acme/Helper.as"),
        "package com.acme { public class Helper { public function value():int { return 1; } } }\n"
            .to_string(),
    )];
    let result = compile_typed(&req).expect("overlaid fixed dependency compiles");
    assert!(result.check_only);
}

#[test]
fn overlay_library_request_is_rejected() {
    let mut req = CompileRequest::library(CompcInvocation::default());
    req.source_overlays = vec![(PathBuf::from("Main.as"), "package {}".to_string())];
    let err = compile_typed(&req).expect_err("library overlays have no seam");
    assert_eq!(err.exit_code(), 1);
    assert_eq!(
        err.records()[0].code.as_deref(),
        Some(ash_compiler::INVALID_REQUEST_CODE)
    );
}

#[test]
fn compile_argv_recovers_derived_output_bytes() {
    let dir = scratch("argv-derived");
    std::fs::write(dir.join("Solo.as"), "package { public class Solo {} }\n").unwrap();
    let argv: Vec<String> = vec![
        format!("--flexlib={}", dir.join("frameworks").display()),
        format!("--load-config={}", dir.join("minimal.xml").display()),
        dir.join("Solo.as").to_string_lossy().into_owned(),
    ];
    let output = compile_argv(&argv, TargetKind::Application).expect("argv compile succeeds");
    assert_eq!(
        output.output_path.as_deref(),
        Some(dir.join("Solo.swf").as_path())
    );
    assert_swf(&output.bytes);
}

#[test]
fn typed_lexer_error_carries_typed_record() {
    let dir = scratch("lexer-record");
    let source = "package {\npublic class T {\nfunction f(): void {\n\u{a7}\u{a7}pop();\n}\n}\n}\n";
    std::fs::write(dir.join("T.as"), source).unwrap();
    let args = app_args(&dir, "T.as", &dir.join("out.swf"));
    let err = compile_typed(&CompileRequest::application(args)).expect_err("must reject");
    assert_eq!(err.exit_code(), 2, "stderr: {}", err.stderr());
    let record = &err.records()[0];
    assert_eq!(record.severity, Severity::Error);
    assert_eq!(record.code.as_deref(), Some("unexpected-character"));
    assert_eq!(record.found, Some('\u{a7}'));
    assert_eq!(record.label.as_deref(), Some("unexpected `\u{a7}`"));
    assert_eq!(record.message, "Syntax error.");
    assert_eq!(record.line, Some(4));
    assert_eq!(record.column, Some(1));
    let span = record.byte_span.expect("typed byte span");
    assert_eq!(source.as_bytes()[span.0], b'\xc2');
    assert_eq!(span.0, span.1);
    // Legacy text stays the reference block shape.
    assert!(
        err.stderr()
            .contains("T.as(4): col: 1 Error: Syntax error."),
        "stderr: {}",
        err.stderr()
    );
}

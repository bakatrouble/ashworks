//! Typed records for semantic (ASC compile) diagnostics: code, byte
//! span, severity, rendered coordinates and include-origin remaps.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ash_compiler::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use ash_compiler::{CompileRequest, Severity, compile_typed};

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
        "flex-semantic-records-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("frameworks")).expect("create scratch dir");
    std::fs::write(dir.join("minimal.xml"), MINIMAL_CONFIG).expect("write minimal config");
    dir
}

fn scratch_with_warnings(tag: &str) -> PathBuf {
    let dir = scratch(tag);
    let config = MINIMAL_CONFIG
        .replace(
            "<strict>true</strict>",
            "<strict>true</strict>\n      <show-actionscript-warnings>true</show-actionscript-warnings>\n      <show-binding-warnings>true</show-binding-warnings>",
        )
        .replace("</flex-config>", "   <warnings>true</warnings>\n</flex-config>");
    std::fs::write(dir.join("minimal.xml"), config).expect("write warnings config");
    dir
}

fn app_args(dir: &Path, main: &str) -> CompileRequest {
    let mut args = MxmlcArgs::default();
    args.tokens.flexlib = Some(dir.join("frameworks").to_string_lossy().into_owned());
    args.invocation.load_config = vec![dir.join("minimal.xml").to_string_lossy().into_owned()];
    args.output.output = Some(dir.join("out.swf").to_string_lossy().into_owned());
    args.file_specs = vec![dir.join(main).to_string_lossy().into_owned()];
    CompileRequest::application(args)
}

#[test]
fn unresolved_import_carries_code_span_and_legacy_text() {
    let dir = scratch("import");
    let source = "package {\nimport a.B;\nimport c.D;\npublic class T {}\n}\n";
    let path = dir.join("T.as");
    std::fs::write(&path, source).unwrap();
    let err = compile_typed(&app_args(&dir, "T.as")).expect_err("missing imports fail");
    assert_eq!(err.exit_code(), 2, "stderr: {}", err.stderr());
    let records = err.records();
    assert_eq!(records.len(), 2, "{records:?}");
    for (record, (line, col, token)) in records.iter().zip([(2, 9, "a"), (3, 9, "c")]) {
        assert_eq!(record.severity, Severity::Error);
        assert_eq!(record.code.as_deref(), Some("unresolved-import"));
        assert_eq!(record.line, Some(line));
        assert_eq!(record.column, Some(col));
        let span = record.byte_span.expect("typed span");
        assert_eq!(&source[span.0..span.1], token, "{record:?}");
    }
    // Legacy text is byte-identical to the pre-record shape.
    let target = path.to_string_lossy();
    assert_eq!(
        err.stderr(),
        format!(
            "{target}(2): col: 9 Error: Definition a:B could not be found.\n\nimport a.B;\n        ^\n\n{target}(3): col: 9 Error: Definition c:D could not be found.\n\nimport c.D;\n        ^\n"
        )
    );
}

#[test]
fn undefined_property_and_method_carry_typed_records() {
    let dir = scratch("undef");
    let source = "package {\npublic class U {\npublic function U() {\n  var v = nope;\n}\n}\n}\n";
    std::fs::write(dir.join("U.as"), source).unwrap();
    let err = compile_typed(&app_args(&dir, "U.as")).expect_err("undefined property fails");
    let record = &err.records()[0];
    assert_eq!(record.severity, Severity::Error);
    assert_eq!(record.code.as_deref(), Some("unfound-property"));
    assert_eq!(record.message, "Access of undefined property nope.");
    assert_eq!((record.line, record.column), (Some(4), Some(11)));
    let span = record.byte_span.expect("typed span");
    assert_eq!(&source[span.0..span.1], "nope", "{record:?}");

    let dir = scratch("undef-method");
    let source =
        "package {\npublic class M {\npublic function M() {\n  missingMethod();\n}\n}\n}\n";
    std::fs::write(dir.join("M.as"), source).unwrap();
    let err = compile_typed(&app_args(&dir, "M.as")).expect_err("undefined method fails");
    let record = &err.records()[0];
    assert_eq!(record.code.as_deref(), Some("undefined-method"));
    assert_eq!(
        record.message,
        "Call to a possibly undefined method missingMethod."
    );
    assert_eq!((record.line, record.column), (Some(4), Some(3)));
    let span = record.byte_span.expect("typed span");
    assert_eq!(&source[span.0..span.1], "missingMethod", "{record:?}");
}

#[test]
fn semantic_warning_record_keeps_severity_code_and_span() {
    let dir = scratch("warning");
    let source = "package {\npublic class W {\nvar x;\n}\n}\n";
    std::fs::write(dir.join("W.as"), source).unwrap();
    let result = compile_typed(&app_args(&dir, "W.as")).expect("warning-only compile succeeds");
    let no_type = result
        .diagnostics
        .iter()
        .find(|record| record.code.as_deref() == Some("no-type-decl"))
        .expect("no-type-decl warning record");
    assert_eq!(no_type.severity, Severity::Warning);
    assert_eq!(no_type.message, "variable 'x' has no type declaration.");
    assert_eq!((no_type.line, no_type.column), (Some(3), Some(5)));
    let span = no_type.byte_span.expect("typed span");
    assert_eq!(&source[span.0..span.1], "x", "{no_type:?}");
    assert!(
        result
            .diagnostics
            .iter()
            .any(|record| record.code.as_deref() == Some("missing-namespace-decl")),
        "scoped-warning record: {:?}",
        result.diagnostics
    );
}

#[test]
fn include_origin_semantic_error_remaps_record_coordinates() {
    let dir = scratch("include");
    let main =
        "package {\npublic class Main {\npublic function Main() {\ninclude \"frag.as\";\n}\n}\n}\n";
    std::fs::write(dir.join("Main.as"), main).unwrap();
    std::fs::write(dir.join("frag.as"), "var v = nope;\n").unwrap();
    let err = compile_typed(&app_args(&dir, "Main.as")).expect_err("included error fails");
    let record = &err.records()[0];
    assert_eq!(record.code.as_deref(), Some("unfound-property"));
    assert_eq!(record.message, "Access of undefined property nope.");
    assert_eq!(
        (record.line, record.column),
        (Some(1), Some(9)),
        "include-origin coordinates remapped like the text: {record:?}"
    );
    assert!(record.byte_span.is_some());
    assert!(
        err.stderr()
            .contains("Main.as(1): col: 9 Error: Access of undefined property nope."),
        "stderr: {}",
        err.stderr()
    );
}

#[test]
fn text_scanned_deprecation_and_bindable_warnings_carry_records() {
    let dir = scratch_with_warnings("deprecation");
    let source = "package {\npublic class D {\npublic function D() { oldF(); }\n\
[Deprecated(replacement=\"newF\")]\npublic function oldF():void {}\n}\n}\n";
    std::fs::write(dir.join("D.as"), source).unwrap();
    let result =
        compile_typed(&app_args(&dir, "D.as")).expect("deprecation warning compile succeeds");
    let record = result
        .diagnostics
        .iter()
        .find(|record| record.code.as_deref() == Some("deprecation-warning"))
        .expect("deprecation-warning record");
    assert_eq!(record.severity, Severity::Warning);
    assert_eq!(
        record.message,
        "'oldF' has been deprecated.  Please use 'newF'."
    );
    assert_eq!(record.line, Some(3));
    assert!(
        result
            .stderr
            .contains("Warning: 'oldF' has been deprecated."),
        "stderr: {}",
        result.stderr
    );

    let dir = scratch_with_warnings("bindable");
    let source = "package {\n[Bindable]\npublic class B {\n[Bindable]\npublic var x:int;\n}\n}\n";
    std::fs::write(dir.join("B.as"), source).unwrap();
    let result = compile_typed(&app_args(&dir, "B.as")).expect("bindable warning compile succeeds");
    let record = result
        .diagnostics
        .iter()
        .find(|record| record.code.as_deref() == Some("bindable-warning"))
        .expect("bindable-warning record");
    assert_eq!(record.severity, Severity::Warning);
    assert_eq!(
        record.message,
        "Class already marked [Bindable]; property-level [Bindable] is redundant and will be ignored."
    );
    assert_eq!(record.line, Some(5));
    assert!(
        result
            .stderr
            .contains("property-level [Bindable] is redundant"),
        "stderr: {}",
        result.stderr
    );
}

//! Typed AS2 compile API tests (FLEX-324 phase 4): script and
//! class compiles through `flex_compiler::compile_as2`, plus
//! structured-error mapping.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use flex_compiler::{As2Project, compile_as2};

fn scratch(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "flex-compiler-as2-{tag}-{}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn write(dir: &Path, rel: &str, content: &str) -> PathBuf {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).unwrap();
    std::fs::write(&path, content).unwrap();
    path
}

#[test]
fn script_compiles_to_swf_bytes() {
    let dir = scratch("script");
    let main = write(&dir, "main.as", "trace(\"hello\");\n");
    let out = compile_as2(&As2Project {
        scripts: vec![main.clone()],
        ..As2Project::default()
    })
    .expect("script must compile");
    assert_eq!(&out.bytes[0..3], b"FWS", "uncompressed SWF expected");
    assert_eq!(out.bytes[3], 15, "SWF version byte");
    assert_eq!(
        out.output_path.as_deref(),
        Some(main.with_extension("swf").as_path())
    );
    assert!(out.output_path.expect("output path").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn class_with_main_compiles() {
    let dir = scratch("class");
    write(
        &dir,
        "Foo.as",
        "class Foo { static function main():Void { trace(1); } }\n",
    );
    let out = compile_as2(&As2Project {
        classes: vec!["Foo".to_string()],
        source_path: vec![dir.clone()],
        output: Some(dir.join("foo.swf")),
        ..As2Project::default()
    })
    .expect("class must compile");
    assert_eq!(&out.bytes[0..3], b"FWS");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn broken_script_maps_to_structured_diagnostics() {
    let dir = scratch("broken");
    let main = write(&dir, "main.as", "var x = ;\n");
    let err = compile_as2(&As2Project {
        scripts: vec![main],
        ..As2Project::default()
    })
    .expect_err("broken script must fail");
    let records = err.records();
    assert!(!records.is_empty(), "expected diagnostics");
    assert!(
        records
            .iter()
            .any(|d| d.severity == flex_compiler::Severity::Error),
        "expected an Error record: {records:?}"
    );
    assert!(
        records
            .iter()
            .any(|d| d.code.as_deref() == Some("flex-as2.parse")),
        "expected flex-as2.parse code: {records:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn as2_error_byte_span_renders_pretty_with_snippet() {
    // FLEX-325: the facade Diagnostic carries the AS2 byte span
    // through, so the pretty reporter (flex-cli-kit) can render
    // the source snippet with a labeled caret — mirroring
    // bin/flex-cli's `to_kit_diagnostic` conversion.
    use flex_cli_kit::{
        ByteSpan, Diagnostic as KitDiagnostic, ReportFormat, SpanLabel, render_diagnostic,
    };

    let dir = scratch("pretty");
    let src = "var x = ;\n";
    let main = write(&dir, "main.as", src);
    let err = compile_as2(&As2Project {
        scripts: vec![main.clone()],
        ..As2Project::default()
    })
    .expect_err("broken script must fail");
    let record = err
        .records()
        .iter()
        .find(|d| d.code.as_deref() == Some("flex-as2.parse"))
        .expect("parse diagnostic present");
    assert_eq!(
        record.byte_span,
        Some((6, 7)),
        "byte span of the `=` token in `var x = ;`"
    );
    let mut kit = if matches!(record.severity, flex_compiler::Severity::Error) {
        KitDiagnostic::error(record.message.clone())
    } else {
        KitDiagnostic::warning(record.message.clone())
    };
    if let Some(code) = &record.code {
        kit = kit.with_code(code.clone());
    }
    if let Some(file) = &record.file {
        kit = kit.with_location(file.clone(), record.line, record.column);
        if let Some((start, end)) = record.byte_span {
            kit = kit.with_label(SpanLabel::primary(
                Some(file.clone()),
                Some(src.to_string()),
                ByteSpan::new(start, end),
                "",
            ));
        }
    }
    let rendered = render_diagnostic(&kit, ReportFormat::Pretty, false);
    assert!(
        rendered.contains("flex-as2.parse"),
        "pretty output must carry the diagnostic code:\n{rendered}"
    );
    assert!(
        rendered.contains("var x = ;"),
        "pretty output must show the source line:\n{rendered}"
    );
    assert!(
        rendered.contains('^') || rendered.contains('━'),
        "pretty output must draw the caret underline:\n{rendered}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

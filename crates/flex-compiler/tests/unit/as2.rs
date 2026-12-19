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

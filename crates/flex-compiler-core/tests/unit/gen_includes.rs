//! `include "…"` expansion over generated AS3 (MXML `generate` stage,
//! public API only): inline script includes splice sibling files into
//! the generated class like the ASC scanner, and a missing sibling
//! reports the reference `Unable to open included file` diagnostic at
//! its MXML line instead of the follow-on undefined-property cascade.

use flex_compiler_core::{
    CompileConfig, CompileError, Driver, LinkInput, MxmlAdapter, NullBenchmark, Source,
    SubCompiler, mime,
};

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_geninc_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Minimal application whose script includes `DataIntro.as` and binds
/// a property from it. Returns (text, 1-based include line).
fn app_text() -> (String, u32) {
    let lines = [
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:s=\"library://ns.adobe.com/flex/spark\">",
        "  <fx:Script>",
        "    include \"DataIntro.as\"",
        "  </fx:Script>",
        "  <s:Label text=\"{flatLabel}\"/>",
        "</s:Application>",
    ];
    (lines.join("\n"), 3)
}

fn compile_app(dir: &std::path::Path) -> Result<LinkInput, String> {
    let (text, _) = app_text();
    std::fs::write(dir.join("Main.mxml"), &text).unwrap();
    let mxml = MxmlAdapter::new();
    let source = Source::file(dir.join("Main.mxml"), mime::MXML);
    let mut benchmark = NullBenchmark;
    let mut symbols = flex_compiler_core::SymbolTable::default();
    let mut prelink = flex_compiler_core::NoPreLink;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&mxml as &dyn SubCompiler],
        &mut benchmark,
    );
    driver
        .compile(vec![source], &mut symbols, &mut prelink)
        .map_err(|err| err.to_string())
}

#[test]
fn inline_include_splices_sibling_into_generated_class() {
    // `flatLabel` is declared only in the included file; without the
    // splice the binding check reports it as undefined.
    let dir = scratch_dir("present");
    std::fs::write(
        dir.join("DataIntro.as"),
        "private var flatLabel:String = \"hi\";\n",
    )
    .unwrap();
    compile_app(&dir).expect("included sibling resolves the binding");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_inline_include_reports_open_error_at_mxml_line() {
    let dir = scratch_dir("missing");
    let (_, include_line) = app_text();
    let err = compile_app(&dir).expect_err("missing include fails");
    let want = format!(
        "({include_line}):  Error: Unable to open included file: {}.",
        dir.join("DataIntro.as").display()
    );
    assert!(err.contains(&want), "want {want:?} in:\n{err}");
    assert!(
        !err.contains("Access of undefined property flatLabel"),
        "cascade must not surface:\n{err}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn missing_inline_include_is_reported_diagnostics() {
    // The failure is a pre-rendered diagnostics block (exit == error
    // count), not a stage failure wrapper.
    let dir = scratch_dir("missing_diag");
    let (text, _) = app_text();
    std::fs::write(dir.join("Main.mxml"), &text).unwrap();
    let mxml = MxmlAdapter::new();
    let source = Source::file(dir.join("Main.mxml"), mime::MXML);
    let mut benchmark = NullBenchmark;
    let mut symbols = flex_compiler_core::SymbolTable::default();
    let mut prelink = flex_compiler_core::NoPreLink;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&mxml as &dyn SubCompiler],
        &mut benchmark,
    );
    let err = driver
        .compile(vec![source], &mut symbols, &mut prelink)
        .unwrap_err();
    let CompileError::ReportedDiagnostics { errors, .. } = err else {
        panic!("expected ReportedDiagnostics, got {err:?}");
    };
    assert_eq!(errors, 1);
    std::fs::remove_dir_all(&dir).ok();
}

//! CSS adapter abort-path tests (split from `adapters` for the
//! 400-line layout cap).

use flex_as3::adapters::CssAdapter;
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{
    CompileConfig, CompileError, NoPreLink, Source, SubCompiler, SymbolTable, mime,
};

/// CSS aborts render absolute workdir paths with warnings interleaved before errors (reference block order).
#[test]
fn css_adapter_abort_uses_absolute_paths_warnings_first() {
    let dir = std::env::temp_dir().join(format!(
        "flex-css-abort-{}-{}",
        std::process::id(),
        "warnings-first"
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let css_path = dir.join("Main.css");
    std::fs::write(
        &css_path,
        "@font-face {\n  fontFamily: \"NoSrcFace\";\n}\nglobal { color: red; }\n",
    )
    .expect("temp css");
    let css = CssAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&css as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::file(css_path.clone(), mime::CSS)];
    let error = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect_err("font-face without source aborts");
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 2, "{body}");
    let absolute = css_path.to_string_lossy().into_owned();
    assert!(body.contains(&absolute), "{body}");
    let warning = body.find("Warning:").expect("warning block");
    let first_error = body.find("Error:").expect("error block");
    assert!(warning < first_error, "{body}");
    std::fs::remove_dir_all(&dir).ok();
}

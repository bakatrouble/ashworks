//! External `source=` diagnostics for MXML language tags
//! (`SyntaxAnalyzer.java:107-148,180-280,591-669`): Script/Style/
//! Model/Primitive not-found errors, binding-expression sources,
//! and ignore-inline warnings, plus the generated `include`
//! rewrite for `<fx:Script source="…">`.

use flex_as3::adapters::{AscAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{
    CompileConfig, CompileError, NoPreLink, Source, SubCompiler, SymbolTable, mime,
};

/// Drive one inline root through a single adapter, returning the abort.
fn drive_inline(
    adapter: &dyn SubCompiler,
    name: &str,
    mime_type: &str,
    text: &str,
) -> Result<(), CompileError> {
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(CompileConfig::default(), vec![adapter], &mut bench);
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(name, mime_type, text)];
    driver.compile(roots, &mut symbols, &mut pre).map(|_| ())
}

/// File-based full drive (all adapters) for `source=` shapes that
/// need a generated class / unit diagnostics.
fn drive_file_full(main: &std::path::Path) -> Result<flex_driver::LinkInput, CompileError> {
    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        flex_as3::adapters::CssAdapter::new(),
        flex_driver::SwcAdapter::new(),
    );
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    driver.compile(
        vec![Source::file(main.to_path_buf(), mime::MXML)],
        &mut symbols,
        &mut pre,
    )
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const APP_HEAD: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
    <s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" \
    xmlns:mx=\"library://ns.adobe.com/flex/mx\">\n";

/// `ScriptNotFound` (`SyntaxAnalyzer.java:609-613`): a `source` that
/// does not resolve is an analysis error at the Script line, not a
/// silent drop.
#[test]
fn mxml_script_source_missing_reports_external_file_error() {
    let dir = scratch_dir("scriptsrc-missing");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        format!("{APP_HEAD}<fx:Script source=\"nope.as\"/>\n</s:Application>"),
    )
    .expect("temp mxml");
    let error = drive_file_full(&main).unwrap_err();
    let CompileError::ReportedDiagnostics { body, errors, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Main.mxml(3): Error: Problem finding external file: nope.as"),
        "{body}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Binding-expression `source` is a compile-time error
/// (`CompileTimeAttributeBindingExpressionUnsupported`,
/// `SyntaxAnalyzer.java:603-606`) before any file lookup.
#[test]
fn mxml_script_source_binding_expression_is_compile_time_error() {
    let text = format!("{APP_HEAD}<fx:Script source=\"{{x}}\"/>\n</s:Application>");
    let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, &text).unwrap_err();
    let CompileError::ReportedDiagnostics { body, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert!(
        body.contains(
            "Data binding expressions not supported with attributes processed at compile time."
        ),
        "{body}"
    );
}

/// `IgnoreInlineScript` warning + the generated `include` rewrite:
/// a resolvable `source` beside an inline body compiles, warns, and
/// the generated class splices the fragment (`include "ext.as";`).
#[test]
fn mxml_script_source_with_inline_body_warns_and_includes() {
    let dir = scratch_dir("scriptsrc-inline");
    std::fs::write(dir.join("ext.as"), "private function extFn():void {}\n").expect("temp frag");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        format!(
            "{APP_HEAD}<fx:Script source=\"ext.as\">private function inner():void {{}}</fx:Script>\n</s:Application>"
        ),
    )
    .expect("temp mxml");
    let link = drive_file_full(&main).expect("source script must compile");
    let unit = &link.units[0];
    let diags = unit.diags.texts().collect::<Vec<_>>().join("\n");
    assert!(
        diags.contains("Ignoring inline script because a source was specified."),
        "{diags}"
    );
    let code = unit.generated.text().expect("generated text");
    assert!(code.contains("include \"ext.as\";"), "{code}");
    std::fs::remove_dir_all(&dir).ok();
}

/// `StylesheetNotFound` (`SyntaxAnalyzer.java:147`) for a missing
/// external stylesheet at the `source` attribute line.
#[test]
fn mxml_style_source_missing_reports_stylesheet_not_found() {
    let dir = scratch_dir("stylesrc-missing");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        format!("{APP_HEAD}<fx:Style source=\"nope.css\"/>\n</s:Application>"),
    )
    .expect("temp mxml");
    let error = drive_file_full(&main).unwrap_err();
    let CompileError::ReportedDiagnostics { body, .. } = error else {
        panic!("expected pre-rendered diagnostics, got {error:?}");
    };
    assert!(
        body.contains("Problem finding external stylesheet: nope.css"),
        "{body}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// `IgnoreEmbeddedStylesheet` warning: inline CSS beside `source`
/// is ignored (the external file is the one parsed).
#[test]
fn mxml_style_source_with_inline_body_warns() {
    let dir = scratch_dir("stylesrc-inline");
    std::fs::write(
        dir.join("ext.css"),
        "@namespace s \"library://ns.adobe.com/flex/spark\";\ns|Application { color: #FF0000; }\n",
    )
    .expect("temp css");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        format!(
            "{APP_HEAD}<fx:Style source=\"ext.css\">s|Label {{ color: #00FF00; }}</fx:Style>\n</s:Application>"
        ),
    )
    .expect("temp mxml");
    let link = drive_file_full(&main).expect("external style must compile");
    let diags = link.units[0].diags.texts().collect::<Vec<_>>().join("\n");
    assert!(
        diags.contains("Ignoring embedded stylesheet because a source file was defined."),
        "{diags}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// `ModelNotFound` / `PrimitiveFileNotFound` external-source arms
/// rendered through the shared external-source validation.
#[test]
fn mxml_model_and_primitive_source_missing_report_not_found() {
    for (body, needle) in [
        (
            "<fx:Declarations><fx:Model id=\"m\" source=\"nope.xml\"/></fx:Declarations>",
            "Problem finding external Model: nope.xml",
        ),
        (
            "<fx:Declarations><fx:String id=\"s\" source=\"nope.txt\"/></fx:Declarations>",
            "Problem finding external file: nope.txt",
        ),
    ] {
        let text = format!("{APP_HEAD}{body}\n</s:Application>");
        let error = drive_inline(&MxmlAdapter::new(), "Main.mxml", mime::MXML, &text).unwrap_err();
        let CompileError::ReportedDiagnostics {
            body: body_text, ..
        } = error
        else {
            panic!("expected pre-rendered diagnostics, got {error:?}");
        };
        assert!(body_text.contains(needle), "{needle}: {body_text}");
    }
}

/// `IgnoringCDATA` (`AnonymousObjectGraphBuilder.java:134`): the
/// `fx:Model` root element's text child warns through the builder
/// warning channel at compile success.
#[test]
fn model_cdata_child_warns_ignoring() {
    let dir = scratch_dir("model-cdata-warn");
    let main = dir.join("Main.mxml");
    std::fs::write(
        &main,
        format!(
            "{APP_HEAD}<fx:Declarations><fx:Model id=\"m\"><foo>bar<baz>1</baz></foo></fx:Model></fx:Declarations>\n</s:Application>"
        ),
    )
    .expect("temp mxml");
    let link = drive_file_full(&main).expect("model document must compile");
    let diags = link.units[0].diags.texts().collect::<Vec<_>>().join("\n");
    assert!(
        diags.contains("Ignoring bar CDATA because other XML elements exist..."),
        "{diags}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

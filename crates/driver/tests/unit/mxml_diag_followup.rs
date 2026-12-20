//! Follow-up MXML `<fx:Script>` diagnostics (split from
//! `mxml_script_diag` for the 400-line cap, same harness):
//! same-line var-statement dedup grouping and source-path import
//! seeding. The framework chain is stubbed as `.as` sources; a
//! dummy `.swc` seed flips the catalog out of thin mode.

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, LinkInput, NullBenchmark, SwcAdapter};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "flex-core-mxml-script-{name}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn write_stub(dir: &std::path::Path, rel: &str, text: &str) -> String {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&path, text).expect("write stub");
    path.to_string_lossy().into_owned()
}

/// Symbols seeded with the stub framework chain (Application ->
/// UIComponent with public x accessor aliased under both interfaces).
fn seeded_symbols(dir: &std::path::Path) -> SymbolTable {
    let mut symbols = SymbolTable::default();
    for (qname, rel, text) in [
        (
            "mx.core.IFlexDisplayObject",
            "mx/core/IFlexDisplayObject.as",
            "package mx.core { public interface IFlexDisplayObject { function get x():Number; function set x(v:Number):void; } }",
        ),
        (
            "mx.core.IVisualElement",
            "mx/core/IVisualElement.as",
            "package mx.core { public interface IVisualElement { function get x():Number; function set x(v:Number):void; } }",
        ),
        (
            "mx.core.UIComponent",
            "mx/core/UIComponent.as",
            "package mx.core { import mx.core.IFlexDisplayObject; import mx.core.IVisualElement; public class UIComponent implements IFlexDisplayObject, IVisualElement { public function get x():Number { return 0; } public function set x(v:Number):void {} } }",
        ),
        (
            "spark.components.Application",
            "spark/components/Application.as",
            "package spark.components { import mx.core.UIComponent; public class Application extends UIComponent {} }",
        ),
        (
            "spark.components.Label",
            "spark/components/Label.as",
            "package spark.components { public class Label { public var text:String = \"\"; } }",
        ),
    ] {
        let path = write_stub(dir, rel, text);
        symbols.define_str(qname, &path);
    }
    // One dummy SWC-sourced definition flips the catalog out of thin
    // mode (see `check_generated_scripts`): name resolution then
    // diagnoses against the (otherwise stub-only) catalog.
    symbols.define_str("flash.display.Sprite", "/nonexistent/playerglobal.swc");
    symbols
}

fn compile_mxml(text: &str) -> Result<LinkInput, String> {
    compile_mxml_with_adapter(text, &MxmlAdapter::new())
}

fn compile_mxml_with_adapter(text: &str, mxml: &MxmlAdapter) -> Result<LinkInput, String> {
    let dir = scratch("main");
    let mut symbols = seeded_symbols(&dir);
    let (asc, css, swc) = (AscAdapter::new(), CssAdapter::new(), SwcAdapter::new());
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, mxml, &swc, &css],
        &mut bench,
    );
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Main.mxml", mime::MXML, text)];
    driver
        .compile(roots, &mut symbols, &mut pre)
        .map_err(|e| e.to_string())
}

const HEAD: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx">"#;

fn app(inner: &str) -> String {
    format!("{HEAD}{inner}</s:Application>")
}

fn block(line_text: &str, message: &str) -> String {
    format!("Main.mxml(1):  Error: {message}\n\n{line_text}\n")
}

#[test]
fn same_line_var_statements_each_report_once() {
    // Two `var` statements on one MXML line: the initializer
    // double-evaluation repeats per `VariableDefinitionNode`
    // (`ConstantEvaluator.java:2580-2587` + `:3611`), so the log
    // adapter's last-message-per-line dedup
    // (`AbstractSyntaxTreeLogAdapter.java:88-119`) collapses each
    // statement's repeat — one report per undefined name.
    let text =
        app("<fx:Script><![CDATA[var q = nosuchvar123; var r = nosuchvar456;]]></fx:Script>");
    let err = compile_mxml(&text).expect_err("undefined loads");
    assert_eq!(
        err,
        format!(
            "{}\n{}",
            block(&text, "Access of undefined property nosuchvar123."),
            block(&text, "Access of undefined property nosuchvar456.")
        ),
        "{err}"
    );
}

#[test]
fn comma_list_var_statement_repeats_as_block() {
    // One comma-list statement is one `VariableDefinitionNode`:
    // its second evaluation re-emits both bindings (`u1, u2, u1,
    // u2`), and the alternating messages pass the adapter.
    let text = app("<fx:Script><![CDATA[var q = nosuchvar123, r = nosuchvar456;]]></fx:Script>");
    let err = compile_mxml(&text).expect_err("undefined loads");
    let one_pass = format!(
        "{}\n{}",
        block(&text, "Access of undefined property nosuchvar123."),
        block(&text, "Access of undefined property nosuchvar456.")
    );
    assert_eq!(err, format!("{one_pass}\n{one_pass}"), "{err}");
}

#[test]
fn source_path_import_class_seeds_chain_typing() {
    // A source-path sibling class (`bw.Plain`) is invisible to the
    // definition census until seeded from the Script import
    // (`SourcePath.findFile`, `SourcePath.java:146-163`): without
    // the seed, `new Plain()` reads undefined in generated-Script
    // analysis and chain segments through Plain stay silent.
    let dir = scratch("srcpath");
    let plain_dir = dir.join("bw");
    std::fs::create_dir_all(&plain_dir).expect("mkdir");
    std::fs::write(
        plain_dir.join("Plain.as"),
        "package bw { public class Plain { public var value:String = \"v\"; } }",
    )
    .expect("write Plain.as");
    let source_path =
        flex_resolve::SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let text = app(
        "<fx:Script><![CDATA[ import bw.Plain; public var plain:Plain = new Plain(); ]]></fx:Script>\
         <s:Label text=\"{plain.value}\"/>",
    );
    let link = compile_mxml_with_adapter(&text, &MxmlAdapter::with_source_path(source_path))
        .expect("source-path Plain resolves");
    let joined = link.units[0].diags.texts().collect::<Vec<_>>().join("\n");
    assert!(
        joined.contains("Data binding will not be able to detect assignments to \"plain\""),
        "{joined}"
    );
    assert!(
        joined.contains("Data binding will not be able to detect assignments to \"value\""),
        "{joined}"
    );
}

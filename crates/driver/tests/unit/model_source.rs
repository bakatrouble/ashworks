//! `<fx:Model source="…">` substitution (`SyntaxAnalyzer.
//! analyze(ModelNode)` port): the external file's root replaces
//! the model node's children before codegen, so the generated
//! initializer carries the file's properties.

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

const MODEL_SOURCE_MAIN: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
    <fx:Declarations>
        <fx:Model id="m1" source="model.xml"/>
    </fx:Declarations>
    <s:Label id="l1" text="{m1.name}"/>
</s:Application>"#;

#[test]
fn model_source_file_substitutes_into_object_proxy() {
    let dir = std::env::temp_dir().join(format!("flex-model-source-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let main_path = dir.join("Main.mxml");
    std::fs::write(&main_path, MODEL_SOURCE_MAIN).expect("temp main");
    std::fs::write(dir.join("model.xml"), "<data><name>zed</name></data>").expect("temp model");

    let (asc, mxml, css, swc) = (
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    );
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler, &mxml, &swc, &css],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::file(main_path, mime::MXML)];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("model source document must compile");
    let unit = &link.units[0];
    let code = unit.generated.text().expect("generated text");
    for needle in [
        "public var m1: mx.utils.ObjectProxy;",
        "_Main_ObjectProxy1_i",
        "temp.name = \"zed\";",
    ] {
        assert!(code.contains(needle), "missing {needle}:\n{code}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

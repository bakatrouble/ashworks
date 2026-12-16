//! `RepeatersRequireHaloContainerParent` (`ComponentBuilder.
//! processVisualChild`, `builder/ComponentBuilder.java:569-572`):
//! a repeater visual child needs an `isContainer` parent
//! (`StandardDefs.java:762-767`). Needs `FLEX_HOME` for the
//! harvested views (skip precedent: `component_info`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_compiler_core::{
    AscAdapter, CompileConfig, CompileError, CssAdapter, Driver, MxmlAdapter, NoPreLink,
    NullBenchmark, Source, SubCompiler, SwcAdapter, SymbolTable, mime,
};

fn seeded_symbols(flex: &str) -> SymbolTable {
    fn seed_from(swc: &str, symbols: &mut SymbolTable) {
        use std::io::Read;
        let bytes = std::fs::read(swc).unwrap();
        let cursor = std::io::Cursor::new(&bytes);
        let mut archive = zip::ZipArchive::new(cursor).unwrap();
        let mut catalog = String::new();
        archive
            .by_name("catalog.xml")
            .unwrap()
            .read_to_string(&mut catalog)
            .unwrap();
        for chunk in catalog.split("script name=\"").skip(1) {
            let end = chunk.find('"').unwrap_or(chunk.len());
            symbols.define(&chunk[..end].replace('/', "."), swc);
        }
    }

    let mut symbols = SymbolTable::default();
    seed_from(&format!("{flex}/spark.swc"), &mut symbols);
    seed_from(&format!("{flex}/framework.swc"), &mut symbols);
    seed_from(&format!("{flex}/mx/mx.swc"), &mut symbols);
    seed_from(
        &format!("{flex}/player/10.2/playerglobal.swc"),
        &mut symbols,
    );
    symbols
}

fn compile_with_views(source: &str) -> Result<String, (usize, String)> {
    let flex = std::env::var("FLEX_HOME").unwrap_or_default();
    assert!(!flex.is_empty(), "test requires FLEX_HOME");
    let libs = format!("{flex}/frameworks/libs");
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
    let mut symbols = seeded_symbols(&libs);
    let mut pre = NoPreLink;
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source.to_string())];
    match driver.compile(roots, &mut symbols, &mut pre) {
        Ok(input) => Ok(input
            .units
            .iter()
            .filter_map(|unit| unit.generated_text.as_deref())
            .collect::<Vec<_>>()
            .join("\n")),
        Err(CompileError::ReportedDiagnostics { body, errors, .. }) => Err((errors, body)),
        Err(other) => panic!("unexpected compile error: {other:?}"),
    }
}

const SPARK_HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" \
    xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

#[test]
fn repeater_under_spark_group_is_rejected() {
    if std::env::var("FLEX_HOME").unwrap_or_default().is_empty() {
        eprintln!("SKIP repeater_parent: no FLEX_HOME");
        return;
    }
    let source = format!(
        "{SPARK_HEAD}<s:VGroup><mx:Repeater id=\"rep\" count=\"2\">\
         <mx:Label text=\"hi\"/></mx:Repeater></s:VGroup></s:Application>"
    );
    let (errors, body) = compile_with_views(&source).unwrap_err();
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains("Repeaters require a Halo container based parent."),
        "{body}"
    );
}

#[test]
fn repeater_as_document_root_compiles() {
    // A `Repeater` root is itself a container
    // (`StandardDefs.isContainer`, `StandardDefs.java:762-766`):
    // its visual children are descriptor content, not nested
    // declarations requiring `<fx:Declarations>`
    // (`DocumentBuilder.java:666-711` root-placement check).
    if std::env::var("FLEX_HOME").unwrap_or_default().is_empty() {
        eprintln!("SKIP repeater_parent: no FLEX_HOME");
        return;
    }
    let source = "<mx:Repeater xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\" count=\"3\">\
         <mx:Label text=\"hi\"/></mx:Repeater>";
    let code = compile_with_views(source).expect("root repeater must compile");
    assert!(
        code.contains("childDescriptors"),
        "root repeater children ride descriptors:\n{code}"
    );
}

#[test]
fn state_filtered_child_inside_repeater_is_rejected() {
    // `DeclaredAndProceduralWithinRepeater`
    // (`ValueInitializer.java:1040-1046`): a state-filtered model
    // is declaration-ensured for its procedural state factory
    // (`StatesModel.java:222-238`), and generating that body at
    // repeater level > 0 logs the error at the element's line.
    if std::env::var("FLEX_HOME").unwrap_or_default().is_empty() {
        eprintln!("SKIP repeater_parent: no FLEX_HOME");
        return;
    }
    let source = format!(
        "{SPARK_HEAD}<fx:Script><![CDATA[[Bindable] public var items:Array = [\"a\"];]]></fx:Script>\
         <s:states><s:State name=\"normal\"/><s:State name=\"hover\"/></s:states>\
         <mx:VBox><mx:Repeater id=\"rep\" dataProvider=\"{{items}}\">\
         <s:Label includeIn=\"hover\" text=\"{{rep.currentItem}}\"/>\
         </mx:Repeater></mx:VBox></s:Application>"
    );
    let (errors, body) = compile_with_views(&source).unwrap_err();
    assert_eq!(errors, 1, "{body}");
    assert!(
        body.contains(
            "Unable to generate initialization code within Repeater, due to id or data binding on a component that is not a visual child."
        ),
        "{body}"
    );
}

#[test]
fn state_filter_on_repeater_itself_compiles() {
    // The filter sits on the repeater (level 0 for its own model),
    // so no procedural body is generated inside a repeater.
    if std::env::var("FLEX_HOME").unwrap_or_default().is_empty() {
        eprintln!("SKIP repeater_parent: no FLEX_HOME");
        return;
    }
    let source = format!(
        "{SPARK_HEAD}<fx:Script><![CDATA[[Bindable] public var items:Array = [\"a\"];]]></fx:Script>\
         <s:states><s:State name=\"normal\"/><s:State name=\"hover\"/></s:states>\
         <mx:VBox><mx:Repeater id=\"rep\" includeIn=\"hover\" dataProvider=\"{{items}}\">\
         <s:Label text=\"{{rep.currentItem}}\"/>\
         </mx:Repeater></mx:VBox></s:Application>"
    );
    let code = compile_with_views(&source).expect("includeIn on the repeater itself compiles");
    assert!(code.contains("childDescriptors"), "{code}");
}

#[test]
fn repeater_under_halo_container_compiles() {
    if std::env::var("FLEX_HOME").unwrap_or_default().is_empty() {
        eprintln!("SKIP repeater_parent: no FLEX_HOME");
        return;
    }
    let source = format!(
        "{SPARK_HEAD}<mx:VBox><mx:Repeater id=\"rep\" count=\"2\">\
         <mx:Label text=\"hi\"/></mx:Repeater></mx:VBox></s:Application>"
    );
    let code = compile_with_views(&source).expect("halo-parent repeater must compile");
    assert!(
        code.contains("childDescriptors"),
        "repeater children ride descriptors:\n{code}"
    );
}

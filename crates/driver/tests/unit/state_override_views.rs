//! Explicit `<mx:State>` override children resolve their component
//! views (`ComponentBuilder.analyze(StateNode)`, ComponentBuilder.java:
//! 153-164: legacy documents `processChildren`).
//!
//! With the harvested `mx.states.*` views, `SetEventHandler.handler`
//! is an event initializer (`SetEventHandler.as:48` `[Event(name=
//! "handler", type="Object")]`; `EventInitializer.java:89-94,152-206`
//! generates the `___Class_TagN_handler` document function), and the
//! override factories publish no `temp.id`/`temp.document` lines
//! (`ValueInitializer.java:513,533` UIComponent ancestry tests).
//! Needs `FLEX_HOME` (skip precedent: `component_info`).

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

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
            symbols.define_str(&chunk[..end].replace('/', "."), swc);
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

#[test]
fn explicit_state_override_children_get_views() {
    let flex = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex.is_empty() {
        eprintln!("SKIP explicit_state_override_views: no FLEX_HOME");
        return;
    }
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
    let source = "<mx:Application xmlns:mx=\"http://www.adobe.com/2006/mxml\" \
        layout=\"absolute\">\
        <mx:Script><![CDATA[protected function go(e:*):void {}]]></mx:Script>\
        <mx:states>\
        <mx:State name=\"off\"/>\
        <mx:State name=\"on\" basedOn=\"off\">\
        <mx:AddChild relativeTo=\"{box}\"><mx:Button id=\"extra\" label=\"x\"/></mx:AddChild><mx:SetProperty target=\"{box}\" name=\"title\" value=\"hi\"/>\
        <mx:SetEventHandler target=\"{box}\" name=\"click\" handler=\"go(event)\"/>\
        </mx:State></mx:states>\
        <mx:Panel id=\"box\" title=\"t\"/>\
        </mx:Application>";
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source.to_string())];
    let input = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("legacy explicit-state document must compile");
    let code: String = input
        .units
        .iter()
        .filter_map(|unit| unit.generated.text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        code.contains("temp.addEventListener(\"handler\", ___Main_SetEventHandler1_handler);"),
        "handler must wire through the generated document function:\n{code}"
    );
    assert!(
        code.contains("public function ___Main_SetEventHandler1_handler(event:Object):void"),
        "generated handler function missing:\n{code}"
    );
    assert!(
        !code.contains("temp.handler = \"go(event)\";"),
        "handler text must not become a literal property:\n{code}"
    );
    assert!(
        !code.contains("temp.id = \"_Main_AddChild1\";"),
        "non-UIComponent override must not publish an id:\n{code}"
    );
    assert!(
        !code.contains("temp.id = \"_Main_SetProperty1\";"),
        "non-UIComponent override must not publish an id:\n{code}"
    );
    assert!(
        !code.contains("temp.id = \"_Main_SetEventHandler1\";"),
        "non-UIComponent override must not publish an id:\n{code}"
    );
}

/// A state-specific style on a component *inside* an inline
/// `<fx:Component>` companion resolves through the same type table as
/// the host document: Java lowers the inline body as its own unit
/// (`InterfaceCompiler.createInlineComponentUnit`,
/// InterfaceCompiler.java:1418-1473) against the shared `TypeTable`,
/// so `DeclarationHandler.invoke` (`DeclarationHandler.java:115-121`)
/// finds `spark.components.Label`'s `color` style (`[Style(name=
/// "color", format="Color")]` via `BasicInheritingTextStyles.as:93`)
/// and `StatesModel.generatePropertyOverrides`
/// (StatesModel.java:795-796) emits `SetStyleOverride`, not
/// `SetPropertyOverride`. Needs `FLEX_HOME` (skip precedent above).
#[test]
fn inline_companion_descendant_style_becomes_setstyle() {
    let flex = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex.is_empty() {
        eprintln!("SKIP inline_companion_descendant_style: no FLEX_HOME");
        return;
    }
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
    let source = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\" \
        xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
        <s:List id=\"list\"><s:itemRenderer><fx:Component>\
        <s:ItemRenderer>\
        <s:states><s:State name=\"normal\"/><s:State name=\"hovered\"/></s:states>\
        <s:Label text=\"x\" color.hovered=\"0xFF0000\"/>\
        </s:ItemRenderer></fx:Component></s:itemRenderer></s:List>\
        </s:Application>";
    let roots = vec![Source::inline("Main.mxml", mime::MXML, source.to_string())];
    let input = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("inline-renderer document must compile");
    // The inline companion's generated code rides the host unit
    // context until the PreLink batch materializes it
    // (`mxml.extra_unit.<Class>`, renderer_units::record).
    let host = input
        .units
        .iter()
        .find(|unit| unit.source_name.ends_with("Main.mxml"))
        .expect("host unit");
    let code = host
        .context
        .get("mxml.extra_unit.MainInnerClass0")
        .expect("inline companion generated code")
        .to_string();
    assert!(
        code.contains("new mx.states.SetStyle().initializeFromObject({"),
        "Label.color style override must emit SetStyleOverride:\n{code}"
    );
    assert!(
        code.contains("name: \"color\", value: 16711680"),
        "Label.color style value missing:\n{code}"
    );
    assert_eq!(
        code.matches("new mx.states.SetProperty().initializeFromObject({")
            .count(),
        0,
        "no property override may be emitted for a style:\n{code}"
    );
}

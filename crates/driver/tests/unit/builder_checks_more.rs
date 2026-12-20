//! Builder event-handler binding tests (split from
//! `builder_checks` for the 400-line layout cap).

use super::builder_checks::HEAD;
use flex_as3::adapters::MxmlAdapter;
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

#[test]
fn event_handler_braces_are_not_bindings() {
    // `processEventText` skips binding detection: handler bodies are
    // ActionScript snippets and curly braces are part of the language
    // (`AbstractBuilder.java:616-621`), so an anonymous function in a
    // `click` handler must compile — the reference accepts it and the
    // generated handler carries the body verbatim. Spark child
    // (factory path), halo child (descriptor path), and an
    // `mx:Application` root handler (`creationComplete`) each exercise
    // a different dispatch site.
    use flex_as3::adapters::{AscAdapter, CssAdapter};
    use flex_driver::SwcAdapter;
    let compile_ok = |source: &str| {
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
        let roots = vec![Source::inline("Main.mxml", mime::MXML, source.to_string())];
        driver
            .compile(roots, &mut symbols, &mut pre)
            .expect("event handler with braces must compile");
    };
    let handler = "var f:Function = function():Boolean { return true; }; var ok:Boolean = f();";
    compile_ok(&format!(
        "{HEAD}<s:Button id=\"b\" label=\"x\" click=\"{handler}\"/></s:Application>"
    ));
    compile_ok(&format!(
        "<mx:VBox xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:Button id=\"b\" label=\"x\" click=\"{handler}\"/></mx:VBox>"
    ));
    compile_ok(&format!(
        "<mx:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" xmlns:mx=\"library://ns.adobe.com/flex/mx\" \
         creationComplete=\"{handler}\"><mx:Label text=\"hi\"/></mx:Application>"
    ));
}

//! Binding chain typing and segment warnings over the real
//! framework SWCs (needs `FLEX_HOME`; skipped without it, same
//! precedent as `component_info`).
//!
//! The reference analyzes binding expressions in the generated
//! binding functions (ASC `FlowAnalyzer` over
//! `ImplementationCompiler.analyzeBindings`): a chain step missing
//! on the receiver's static type is a 1119 through-a-reference
//! error, and every unwatchable segment warns
//! (`DataBindingFirstPassEvaluator.java:903-1045`).

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, LinkInput, NullBenchmark, SwcAdapter};
use flex_resolve::{CompileConfig, NoPreLink, Source, SubCompiler, SymbolTable, mime};

fn flexlib() -> Option<String> {
    let flex = std::env::var("FLEX_HOME").unwrap_or_default();
    if flex.is_empty() {
        return None;
    }
    Some(format!("{flex}/frameworks/libs"))
}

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
    // Top-level playerglobal classes live inside the `Object` script
    // in the catalog, so name them explicitly (the CLI catalog
    // carries them from its ABC scan).
    symbols.define_str("String", &format!("{flex}/player/10.2/playerglobal.swc"));
    symbols
}

fn compile_mxml(flex: &str, text: &str) -> Result<LinkInput, String> {
    compile_mxml_with(flex, text, &MxmlAdapter::new())
}

fn compile_mxml_with(flex: &str, text: &str, mxml: &MxmlAdapter) -> Result<LinkInput, String> {
    let mut symbols = seeded_symbols(flex);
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

#[test]
fn dateformatter_undefined_method_call_errors() {
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text = app(
        r#"<fx:Declarations><mx:DateFormatter id="df" formatString="YYYY-MM-DD"/></fx:Declarations><s:Label text="{df.formatToString(new Date())}"/>"#,
    );
    let err = compile_mxml(&flex, &text).expect_err("formatToString is not a DateFormatter member");
    assert!(
        err.contains(
            "Error: Call to a possibly undefined method formatToString through a reference with static type mx.formatters:DateFormatter."
        ),
        "{err}"
    );
}

#[test]
fn dateformatter_undefined_property_errors() {
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text = app(
        r#"<fx:Declarations><mx:DateFormatter id="df" formatString="YYYY-MM-DD"/></fx:Declarations><s:Label text="{df.nonsense}"/>"#,
    );
    let err = compile_mxml(&flex, &text).expect_err("nonsense is not a DateFormatter property");
    assert!(
        err.contains(
            "Error: Access of possibly undefined property nonsense through a reference with static type mx.formatters:DateFormatter."
        ),
        "{err}"
    );
}

#[test]
fn string_var_undefined_method_errors_with_bare_type() {
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text = app(
        r#"<fx:Script><![CDATA[ var s:String = "hi"; ]]></fx:Script><s:Label text="{s.nonsenseMethod()}"/>"#,
    );
    let err = compile_mxml(&flex, &text).expect_err("nonsenseMethod is not a String method");
    assert!(
        err.contains(
            "Error: Call to a possibly undefined method nonsenseMethod through a reference with static type String."
        ),
        "{err}"
    );
}

#[test]
fn valid_chain_calls_compile_and_unwatchable_prop_warns() {
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text = app(
        r#"<fx:Declarations><mx:DateFormatter id="df" formatString="YYYY-MM-DD"/></fx:Declarations><s:Label text="{df.format(new Date())}"/><s:Label text="{df.formatString}"/>"#,
    );
    let link = compile_mxml(&flex, &text).expect("valid chains compile");
    let joined = link.units[0].diags.texts().collect::<Vec<_>>().join("\n");
    assert!(
        joined.contains("Data binding will not be able to detect assignments to \"formatString\""),
        "{joined}"
    );
}

#[test]
fn show_binding_warnings_false_silences_segment_warnings() {
    // `-compiler.show-binding-warnings=false` silences the
    // first-pass warning family (`DataBindingFirstPassEvaluator.
    // java:543,1033`, wired at `ImplementationCompiler.java:111`);
    // the ASC lint warning on the same script var still fires.
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text = app(r#"<fx:Script><![CDATA[ var s = "hi"; ]]></fx:Script><s:Label text="{s}"/>"#);
    let link_on = compile_mxml(&flex, &text).expect("valid script compiles");
    let joined_on = link_on.units[0]
        .diags
        .texts()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        joined_on.contains("Data binding will not be able to detect assignments to \"s\""),
        "{joined_on}"
    );
    let link_off = compile_mxml_with(
        &flex,
        &text,
        &MxmlAdapter::new().with_show_binding_warnings(false),
    )
    .expect("valid script compiles");
    let joined_off = link_off.units[0]
        .diags
        .texts()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !joined_off.contains("Data binding will not be able to detect"),
        "{joined_off}"
    );
    assert!(
        joined_off.contains("variable 's' has no type declaration."),
        "{joined_off}"
    );
}

#[test]
fn abstract_service_dynamic_receiver_segments_compile() {
    // `mx.rpc.AbstractService` is a dynamic class
    // (`AbstractService.as:90`): operation/`lastResult` segments
    // resolve dynamically, so the through-a-reference errors stay
    // silent (`ConstantEvaluator.java:556` `!base.isDynamic()`),
    // while the plain (non-bindable) var warns only.
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text = app(r#"<fx:Script><![CDATA[
        import mx.rpc.AbstractService;
        [Bindable] private var svc:AbstractService;
        ]]></fx:Script><s:Label text="{svc.lastResult}"/><s:Label text="{svc.getFoo.lastResult.data}"/><s:Label text="{svc.nosuch}"/>"#);
    compile_mxml(&flex, &text).expect("dynamic AbstractService segments compile");
}

#[test]
fn sealed_receiver_undefined_segment_still_errors() {
    // Control for the dynamic gate above: the same shape on a
    // sealed receiver still errors. (`HTTPService` cannot serve:
    // it extends the dynamic `AbstractService`.)
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text = app(r#"<fx:Script><![CDATA[
        import spark.components.Label;
        [Bindable] private var lab2:Label;
        ]]></fx:Script><s:Label text="{lab2.nosuch}"/>"#);
    let err = compile_mxml(&flex, &text).expect_err("nosuch is not a Label member");
    assert!(
        err.contains(
            "Error: Access of possibly undefined property nosuch through a reference with static type spark.components:Label."
        ),
        "{err}"
    );
}

#[test]
fn fx_binding_destination_undefined_property_errors() {
    let Some(flex) = flexlib() else {
        eprintln!("SKIP binding_chains: no FLEX_HOME");
        return;
    };
    let text =
        app(r#"<fx:Binding source="lab.text" destination="lab.nonsense"/><s:Label id="lab"/>"#);
    let err = compile_mxml(&flex, &text).expect_err("nonsense destination");
    assert!(
        err.contains(
            "Error: Access of possibly undefined property nonsense through a reference with static type spark.components:Label."
        ),
        "{err}"
    );
}

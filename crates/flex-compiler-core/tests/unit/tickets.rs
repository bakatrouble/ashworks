//! Exact file-private ticket assignment through the real driver
//! (public API only): a multi-unit compile where the document host
//! carries bindings, so the generated-companion chain (watcher
//! setup util, FlexInit, Styles, loader subclass) is injected by
//! PreLink and each unit's ticket must come from the batch
//! simulation — host first in its final B1 iteration, Styles first
//! in the PreLink segment, FlexInit before the loader in postRun.
//! Hermetic: an empty SWC catalog still runs the simulation over
//! the application graph (no framework appends).

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, DependencyPreLink, Driver, MxmlAdapter, NullBenchmark,
    Source, SourcePath, SubCompiler, SwcAdapter, SwcLibpath, SymbolTable, mime,
};

fn compile(roots: Vec<Source>, pre_link: &mut DependencyPreLink) -> flex_compiler_core::LinkInput {
    let leaked: &'static (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) = Box::leak(Box::new((
        AscAdapter::new(),
        MxmlAdapter::new(),
        CssAdapter::new(),
        SwcAdapter::new(),
    )));
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![
            &leaked.0 as &dyn SubCompiler,
            &leaked.1,
            &leaked.3,
            &leaked.2,
        ],
        &mut bench,
    );
    let mut symbols = stub_symbols();
    driver
        .compile(roots, &mut symbols, pre_link)
        .expect("compile")
}

/// Framework presence stubs (mirrors `tests/generated_units.rs`).
fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function create(...params):Object{return null;}public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends mx.core.FlexModuleFactory{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-ticket-stubs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut symbols = SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            std::fs::write(&path, text).unwrap();
            symbols.define(qname, &path.to_string_lossy());
        }
    }
    for qname in "spark.components.Label spark.components.Button".split_whitespace() {
        symbols.define(qname, "framework.swc");
    }
    symbols
}

fn ticket_of(input: &flex_compiler_core::LinkInput, name: &str) -> Option<u32> {
    input
        .units
        .iter()
        .find(|unit| unit.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name}"))
        .file_private_ticket
}

fn abc_names(input: &flex_compiler_core::LinkInput, name: &str, needle: &str) {
    let unit = input
        .units
        .iter()
        .find(|unit| unit.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name}"));
    let bytes = unit.bytes.as_ref().expect("unit has ABC bytes");
    let text = String::from_utf8_lossy(bytes);
    assert!(text.contains(needle), "{name} ABC carries {needle}");
}

const BINDING_APP: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <fx:Script><![CDATA[
    [Bindable] public var titleText:String = "x";
  ]]></fx:Script>
  <s:Label text="{titleText}"/>
</s:Application>"#;

/// Host + generated companions: the host mints first in its final
/// B1 iteration ($0, not the old deep-chain `$30`), the watcher
/// companion next ($1 in the empty catalog), Styles first in the
/// PreLink segment ($0), FlexInit then the loader in postRun
/// ($0/$1). The emitted ABC pool names carry the same tickets.
#[test]
fn generated_companion_chain_tickets() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let input = compile(
        vec![Source::inline("Main.mxml", mime::MXML, BINDING_APP)],
        &mut pre,
    );
    assert_eq!(ticket_of(&input, "Main.mxml"), Some(0), "host ticket");
    assert_eq!(
        ticket_of(&input, "_MainWatcherSetupUtil.as"),
        Some(1),
        "watcher companion ticket"
    );
    assert_eq!(
        ticket_of(&input, "_Main_Styles.as"),
        Some(0),
        "Styles segment first mint"
    );
    assert_eq!(
        ticket_of(&input, "_Main_FlexInit-generated.as"),
        Some(0),
        "FlexInit postRun first mint"
    );
    assert_eq!(
        ticket_of(&input, "_Main_mx_managers_SystemManager.as"),
        Some(1),
        "loader subclass after FlexInit"
    );
    abc_names(&input, "Main.mxml", "Main.mxml$0");
    abc_names(
        &input,
        "_MainWatcherSetupUtil.as",
        "_MainWatcherSetupUtil.as$1",
    );
    abc_names(
        &input,
        "_Main_mx_managers_SystemManager.as",
        "_Main_mx_managers_SystemManager.as$1",
    );
}

/// Two plain AS roots: the base class mints $0 first — the
/// subclass's `parse2` is gated on the inheritance dep's typeInfo
/// (`check(i, parse2)`), so its `analyze1` (and mint) lands a wave
/// behind Helper's ($1), regardless of the old Object-only /
/// deep-chain digit classes (Helper `$1` / Main `$30` before).
#[test]
fn as_chain_tickets_follow_source_order() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let input = compile(
        vec![
            Source::inline(
                "Main.as",
                mime::AS,
                "package { public class Main extends Helper { public function Main() {} public function f(o:Object):Object { return o.x; } } }",
            ),
            Source::inline(
                "Helper.as",
                mime::AS,
                "package { public class Helper { public function Helper() {} public function f(o:Object):Object { return o.x; } } }",
            ),
        ],
        &mut pre,
    );
    assert_eq!(ticket_of(&input, "Helper.as"), Some(0), "base class ticket");
    assert_eq!(ticket_of(&input, "Main.as"), Some(1), "subclass ticket");
    abc_names(&input, "Main.as", "Main.as$1");
    abc_names(&input, "Helper.as", "Helper.as$0");
}

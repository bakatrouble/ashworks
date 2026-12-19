//! File-private namespace ranks through the real driver (public
//! API only): the driver assigns each unit its index in the sorted
//! source-name order of the compilation's units at `generate`
//! (FLEX-283; see `docs/workflow/file-private-namespaces.md`), and
//! the emitted ABC pool names carry `<basename>$<rank>`. Hermetic:
//! an empty SWC libpath still compiles the application graph plus
//! the PreLink-generated companion chain (watcher setup util,
//! FlexInit, Styles, loader subclass).

use flex_compiler_core::{
    AscAdapter, CompileConfig, CssAdapter, DependencyPreLink, Driver, GeneratedKind, MxmlAdapter,
    NullBenchmark, Source, SourcePath, SubCompiler, SwcAdapter, SwcLibpath, SymbolTable, mime,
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
    let dir = std::env::temp_dir().join(format!("flex-rank-stubs-{}", std::process::id()));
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

fn rank_of(input: &flex_compiler_core::LinkInput, name: &str) -> Option<u32> {
    input
        .units
        .iter()
        .find(|unit| unit.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name}"))
        .file_private_rank
}

fn abc_carries_rank(input: &flex_compiler_core::LinkInput, name: &str) {
    let unit = input
        .units
        .iter()
        .find(|unit| unit.source_name == name)
        .unwrap_or_else(|| panic!("missing unit {name}"));
    let rank = unit.file_private_rank.expect("unit rank assigned");
    let needle = format!("{name}${rank}");
    let bytes = unit.bytes.as_ref().expect("unit has ABC bytes");
    let text = String::from_utf8_lossy(bytes);
    assert!(text.contains(&needle), "{name} ABC carries {needle}");
}

/// Sorted distinct non-stamp source names of the final unit list:
/// the snapshot the ranks were assigned from (the stamp is excluded
/// by kind, exactly as at assignment time).
fn sorted_names(input: &flex_compiler_core::LinkInput) -> Vec<String> {
    let mut names: Vec<String> = input
        .units
        .iter()
        .filter(|unit| unit.generated_kind != GeneratedKind::FrameworkVersion)
        .map(|unit| unit.source_name.clone())
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

const BINDING_APP: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <fx:Script><![CDATA[
    [Bindable] public var titleText:String = "x";
  ]]></fx:Script>
  <s:Label text="{titleText}"/>
</s:Application>"#;

/// Host + generated companions: every non-stamp unit carries the
/// rank of its source name in sorted order, ranks are unique, and
/// the emitted ABC pool names carry `<basename>$<rank>`.
#[test]
fn generated_companion_chain_ranks() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let input = compile(
        vec![Source::inline("Main.mxml", mime::MXML, BINDING_APP)],
        &mut pre,
    );
    let names = sorted_names(&input);
    let mut ranks: Vec<u32> = Vec::new();
    for unit in &input.units {
        if unit.generated_kind == GeneratedKind::FrameworkVersion {
            assert_eq!(unit.file_private_rank, None, "stamp never ranks");
            continue;
        }
        let expected = u32::try_from(
            names
                .iter()
                .position(|n| n == &unit.source_name)
                .expect("unit in sorted names"),
        )
        .expect("rank fits u32");
        assert_eq!(
            unit.file_private_rank,
            Some(expected),
            "rank of {}",
            unit.source_name
        );
        ranks.push(expected);
    }
    // Units whose emission builds a file-private scope-set entry
    // carry `<basename>$<rank>` in their ABC pool; Styles/FlexInit
    // bodies may never reference the file-private namespace.
    for name in [
        "Main.mxml",
        "_MainWatcherSetupUtil.as",
        "_Main_mx_managers_SystemManager.as",
    ] {
        abc_carries_rank(&input, name);
    }
    ranks.sort_unstable();
    ranks.dedup();
    assert_eq!(
        ranks.len(),
        names.len(),
        "ranks unique over the non-stamp units: {names:?}"
    );
    for companion in [
        "Main.mxml",
        "_MainWatcherSetupUtil.as",
        "_Main_Styles.as",
        "_Main_FlexInit-generated.as",
        "_Main_mx_managers_SystemManager.as",
    ] {
        assert!(rank_of(&input, companion).is_some(), "{companion} ranked");
    }
}

/// Two plain AS roots: ranks follow sorted source-name order
/// (Helper before Main), independent of root input order — the
/// determinism property that replaced the Java ticket simulation.
#[test]
fn as_chain_ranks_follow_sorted_names() {
    let main = || {
        Source::inline(
            "Main.as",
            mime::AS,
            "package { public class Main extends Helper { public function Main() {} public function f(o:Object):Object { return o.x; } } }",
        )
    };
    let helper = || {
        Source::inline(
            "Helper.as",
            mime::AS,
            "package { public class Helper { public function Helper() {} public function f(o:Object):Object { return o.x; } } }",
        )
    };
    for roots in [vec![main(), helper()], vec![helper(), main()]] {
        let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
        let input = compile(roots, &mut pre);
        assert_eq!(rank_of(&input, "Helper.as"), Some(0), "base class rank");
        assert_eq!(rank_of(&input, "Main.as"), Some(1), "subclass rank");
        abc_carries_rank(&input, "Main.as");
        abc_carries_rank(&input, "Helper.as");
    }
}

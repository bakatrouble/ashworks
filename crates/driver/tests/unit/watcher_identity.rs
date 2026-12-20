//! Watcher / version-stamp identity by creation-site kind, not by
//! source name (public API only).
//!
//! * A plain unit literally named `_framework_version` (kind
//!   `None`) is ranked like any unit — the pre-kind name check
//!   skipped it. The real stamp unit carries
//!   `GeneratedKind::FrameworkVersion` and gets no rank.
//! * The generated watcher companion (`GeneratedKind::WatcherSetup`)
//!   keeps its rank next to the host (control: identity unchanged
//!   for name+kind units).

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_prelink::prelink::DependencyPreLink;
use flex_resolve::{
    CompileConfig, GeneratedKind, Source, SourcePath, SubCompiler, SwcLibpath, SymbolTable, mime,
};

fn compile(roots: Vec<Source>, pre_link: &mut DependencyPreLink) -> flex_driver::LinkInput {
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

/// Framework presence stubs (mirrors `tests/unit/tickets.rs`).
fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function create(...params):Object{return null;}public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends mx.core.FlexModuleFactory{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-watcher-stubs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut symbols = SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            std::fs::write(&path, text).unwrap();
            symbols.define_str(qname, &path.to_string_lossy());
        }
    }
    for qname in "spark.components.Label spark.components.Button".split_whitespace() {
        symbols.define_str(qname, "framework.swc");
    }
    symbols
}

const BINDING_APP: &str = r#"<s:Application xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <fx:Script><![CDATA[
    [Bindable] public var titleText:String = "x";
  ]]></fx:Script>
  <s:Label text="{titleText}"/>
</s:Application>"#;

/// The stamp unit appended by `postRun` carries the kind (and no
/// rank); the watcher companion keeps the host-following rank. A
/// hand-rolled plain source that merely shares the stamp's name is
/// ranked normally (name alone never skips).
#[test]
fn framework_stamp_identity_is_kind_not_name() {
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let input = compile(
        vec![Source::inline("Main.mxml", mime::MXML, BINDING_APP)],
        &mut pre,
    );
    let stamp = input
        .units
        .iter()
        .find(|unit| unit.generated.kind() == GeneratedKind::FrameworkVersion)
        .expect("postRun stamp unit");
    assert_eq!(stamp.source_name, "_framework_version");
    assert_eq!(stamp.file_private_rank, None, "stamp never ranks");
    let watcher = input
        .units
        .iter()
        .find(|unit| unit.generated.kind() == GeneratedKind::WatcherSetup)
        .expect("watcher companion unit");
    assert_eq!(watcher.source_name, "_MainWatcherSetupUtil.as");
    // Control: the watcher's rank is its source name's index in the
    // sorted non-stamp source names (right after the host's).
    let mut names: Vec<String> = input
        .units
        .iter()
        .filter(|unit| unit.generated.kind() != GeneratedKind::FrameworkVersion)
        .map(|unit| unit.source_name.clone())
        .collect();
    names.sort_unstable();
    names.dedup();
    let expected = u32::try_from(
        names
            .iter()
            .position(|n| n == &watcher.source_name)
            .expect("watcher in sorted names"),
    )
    .expect("rank fits u32");
    assert_eq!(watcher.file_private_rank, Some(expected), "control rank");

    // Fake stamp name, plain kind: ranked like any root.
    let mut pre = DependencyPreLink::new(SourcePath::default()).with_swc(SwcLibpath::default());
    let fake = compile(
        vec![Source::inline(
            "_framework_version",
            mime::AS,
            "package { public class _FrameworkVersion { public function _FrameworkVersion() {} } }",
        )],
        &mut pre,
    );
    let plain = fake
        .units
        .iter()
        .find(|unit| unit.source_name == "_framework_version")
        .expect("plain root unit");
    assert_eq!(plain.generated.kind(), GeneratedKind::None);
    assert_eq!(
        plain.file_private_rank,
        Some(0),
        "name alone must not skip rank assignment"
    );
}

//! Bindings declared inside a *packaged* MXML component (public API,
//! real driver): the component's own `_<Package>_<Class>WatcherSetupUtil`
//! companion must be generated and linked, exactly as the reference
//! does per bindable host unit (`DataBindingExtension.java:153-160`,
//! `:966-988`; `CompilerAPI.java:3497-3535`). Before the fix the port
//! minted that companion only for the compile target, so a packaged
//! component failed with `Definition _comps_CompWatcherSetupUtil
//! could not be found` at every jobs value.
//!
//! Hermetic: framework stubs mirror `sibling_resolution`; component
//! files live in a scratch dir wired as the compile source path and
//! staged up front (the CLI's component staging shape).

#![expect(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use flex_as3::adapters::{AscAdapter, CssAdapter, MxmlAdapter};
use flex_driver::{Driver, NullBenchmark, SwcAdapter};
use flex_prelink::prelink::DependencyPreLink;
use flex_resolve::{
    CompileConfig, GeneratedKind, Source, SourcePath, SubCompiler, SymbolTable, mime,
};

fn stub_symbols() -> SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function create(...params):Object{return null;}public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nspark.components.Application|Application.as|package spark.components{[Frame(factoryClass=\"mx.managers.SystemManager\")]public class Application extends SkinnableContainer{}}\nspark.components.VGroup|VGroup.as|package spark.components{public class VGroup extends SkinnableContainer{}}\nspark.components.List|List.as|package spark.components{public class List extends SkinnableContainer{public var itemRenderer:Object;}}\nspark.components.supportClasses.ItemRenderer|ItemRenderer.as|package spark.components.supportClasses{public class ItemRenderer extends spark.components.SkinnableContainer{[Bindable] public var data:Object;}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-bindpkg-stubs-{}", std::process::id()));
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
    for qname in "spark.components.Button spark.components.Label spark.components.SkinnableContainer mx.containers.VBox mx.controls.Button".split_whitespace() {
        symbols.define_str(qname, "framework.swc");
    }
    symbols
}

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("flex-bindpkg-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &std::path::Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
}

fn compile(
    dir: &std::path::Path,
    staged: &[&str],
) -> Result<flex_driver::LinkInput, flex_resolve::CompileError> {
    let source_path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let asc = AscAdapter::new().with_source_path(source_path.clone());
    let mxml = MxmlAdapter::with_source_path(source_path.clone());
    let leaked: &'static (AscAdapter, MxmlAdapter, CssAdapter, SwcAdapter) =
        Box::leak(Box::new((asc, mxml, CssAdapter::new(), SwcAdapter::new())));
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
    let mut pre = DependencyPreLink::new(source_path);
    let mut roots = vec![Source::file(dir.join("Main.mxml"), mime::MXML)];
    roots.extend(
        staged
            .iter()
            .map(|rel| Source::file(dir.join(rel), mime::MXML)),
    );
    driver.compile(roots, &mut symbols, &mut pre)
}

const HDR: &str = r#"xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark" xmlns:mx="library://ns.adobe.com/flex/mx""#;

fn comp_doc(prop: &str, value: &str) -> String {
    format!(
        r#"<s:VGroup {HDR}><fx:Script><![CDATA[
            [Bindable]
            public var {prop}:String = "{value}";
        ]]></fx:Script><s:Label id="lab" text="{{{prop}}}"/></s:VGroup>"#
    )
}

fn watcher_units(input: &flex_driver::LinkInput) -> Vec<&flex_resolve::CompilationUnit> {
    input
        .units
        .iter()
        .filter(|unit| unit.generated.kind() == GeneratedKind::WatcherSetup)
        .collect()
}

fn assert_watcher(input: &flex_driver::LinkInput, source: &str, class: &str) {
    let watchers = watcher_units(input);
    let unit = watchers
        .iter()
        .find(|unit| unit.source_name == source)
        .unwrap_or_else(|| {
            panic!(
                "{source} watcher unit linked; watchers present: {:?}; all units: {:?}",
                watchers.iter().map(|u| &u.source_name).collect::<Vec<_>>(),
                input
                    .units
                    .iter()
                    .map(|u| &u.source_name)
                    .collect::<Vec<_>>()
            )
        });
    assert!(
        unit.defs
            .definitions()
            .any(|def| def == flex_ids::QName::parse_any(class)),
        "{source} defines {class}: {:?}",
        unit.defs.definitions().collect::<Vec<_>>()
    );
}

/// Single packaged component: its own binding plus a host binding to
/// its `[Bindable]` property both compile, and the packaged watcher
/// companion is linked (the reference generates
/// `_comps_CompWatcherSetupUtil.as`).
#[test]
fn packaged_comp_bindings_link_own_watcher() {
    let dir = scratch_dir("single");
    write(&dir, "comps/Comp.mxml", &comp_doc("title", "hello"));
    write(
        &dir,
        "Main.mxml",
        &format!(
            r#"<s:Application {HDR} xmlns:c="comps.*"><c:Comp id="comp"/><s:Label text="{{comp.title}}"/></s:Application>"#
        ),
    );
    let input = compile(&dir, &["comps/Comp.mxml"]).expect("packaged comp document compiles");
    assert_watcher(
        &input,
        "_comps_CompWatcherSetupUtil.as",
        "_comps_CompWatcherSetupUtil",
    );
    assert_watcher(&input, "_MainWatcherSetupUtil.as", "_MainWatcherSetupUtil");
    let comp = input
        .units
        .iter()
        .find(|unit| {
            unit.defs
                .definitions()
                .any(|q| q == flex_ids::QName::parse_any("comps.Comp"))
        })
        .expect("comps.Comp unit linked");
    let code = comp.generated.text().unwrap_or_default();
    assert!(
        code.contains("getDefinitionByName(\"_comps_CompWatcherSetupUtil\")"),
        "generated initializer names the packaged watcher:\n{code}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Nested packaged components: `Outer` (package `comps`) instantiates
/// `Inner` (same package) and binds both ways; each packaged host
/// earns its own watcher companion.
#[test]
fn nested_packaged_comps_link_each_watcher() {
    let dir = scratch_dir("nested");
    write(&dir, "comps/Inner.mxml", &comp_doc("label", "in"));
    write(
        &dir,
        "comps/Outer.mxml",
        &format!(
            r#"<s:VGroup {HDR} xmlns:c="comps.*"><fx:Script><![CDATA[
                [Bindable]
                public var title:String = "out";
            ]]></fx:Script><c:Inner id="inner" label="{{title}}"/><s:Label text="{{inner.label}}"/></s:VGroup>"#
        ),
    );
    write(
        &dir,
        "Main.mxml",
        &format!(r#"<s:Application {HDR} xmlns:c="comps.*"><c:Outer id="o"/></s:Application>"#),
    );
    let input = compile(&dir, &["comps/Outer.mxml", "comps/Inner.mxml"])
        .expect("nested packaged comps compile");
    assert_watcher(
        &input,
        "_comps_InnerWatcherSetupUtil.as",
        "_comps_InnerWatcherSetupUtil",
    );
    assert_watcher(
        &input,
        "_comps_OuterWatcherSetupUtil.as",
        "_comps_OuterWatcherSetupUtil",
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Multiple packaged components-side by side: every one links its
/// own watcher companion (no first-wins/single-main shortcut).
#[test]
fn multiple_packaged_comps_link_each_watcher() {
    let dir = scratch_dir("multi");
    write(&dir, "comps/A.mxml", &comp_doc("v", "a"));
    write(&dir, "comps/B.mxml", &comp_doc("v", "b"));
    write(
        &dir,
        "Main.mxml",
        &format!(
            r#"<s:Application {HDR} xmlns:c="comps.*"><c:A id="a"/><c:B id="b"/><s:Label text="{{a.v}}"/><s:Label text="{{b.v}}"/></s:Application>"#
        ),
    );
    let input =
        compile(&dir, &["comps/A.mxml", "comps/B.mxml"]).expect("multiple packaged comps compile");
    assert_watcher(
        &input,
        "_comps_AWatcherSetupUtil.as",
        "_comps_AWatcherSetupUtil",
    );
    assert_watcher(
        &input,
        "_comps_BWatcherSetupUtil.as",
        "_comps_BWatcherSetupUtil",
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Inline `<fx:Component>` itemRenderer companion: bindings
/// rooted at `outerDocument` (typed by the host document class)
/// and at the renderer's `data` both mint the companion's own
/// watcher util with the full chains
/// (`DocumentNode.inlineDocumentNode`, `:81-84`;
/// `DataBindingExtension.java:153-160`).
#[test]
fn inline_renderer_outer_document_bindings_link_watcher() {
    let dir = scratch_dir("inlineouter");
    write(
        &dir,
        "Main.mxml",
        &format!(
            r#"<s:Application {HDR}><s:List id="lst"><s:itemRenderer><fx:Component><s:ItemRenderer><s:Label text="{{data}}"/><s:Label text="{{outerDocument.dummy}}"/></s:ItemRenderer></fx:Component></s:itemRenderer></s:List><s:Label id="dummy" text="x"/></s:Application>"#
        ),
    );
    let input = compile(&dir, &[]).expect("inline renderer document compiles");
    assert_watcher(
        &input,
        "_MainInnerClass0WatcherSetupUtil.as",
        "_MainInnerClass0WatcherSetupUtil",
    );
    // The recorded companion watcher chains carry both roots.
    let host = input
        .units
        .iter()
        .find(|unit| {
            unit.defs
                .definitions()
                .any(|q| q == flex_ids::QName::parse_any("Main"))
        })
        .expect("host unit linked");
    let encoded = host
        .context
        .get("mxml.extra_watcher.MainInnerClass0")
        .expect("companion watcher chains recorded");
    for needle in [
        "0:data@propertyChange:0",
        "outerDocument@propertyChange:1.dummy@propertyChange:2",
    ] {
        assert!(
            encoded.contains(needle),
            "companion chains missing {needle}: {encoded}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

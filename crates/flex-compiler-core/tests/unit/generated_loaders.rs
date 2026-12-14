//! Generated loader/watcher/bundle/resource emitters (split from `generated`).

use flex_compiler_core::codegen::{
    EmbedAsset, FlexInitData, FrameInfo, LoaderData, LoaderKind, ResourceModuleData, StylesData,
    WatcherData, emit_flex_init, emit_loader, emit_resource_bundle_info, emit_resource_module,
    emit_styles, emit_watcher_setup_util, factory_class, flex_init_class, flex_init_source,
    is_loader_root, keep_name, loader_class, mxml_root_local, sanitize, scrape_mixins,
    scrape_resource_bundles, styles_class, watcher_setup_class,
};

fn parses(code: &str) -> bool {
    asc_frontend::parser::parse(code).is_ok()
}

#[test]
fn watcher_array_chain_emitter_parses() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![(0, vec!["arr@propertyChange".into(), "[0]".into()])]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(
        watcher.contains("new mx.binding.ArrayElementWatcher(target, function():* { return 0; }")
    );
    assert!(watcher.contains("watchers[1].arrayWatcher = watchers[0];"));
}

#[test]
fn bundle_info_emitter_parses() {
    let info = emit_resource_bundle_info(&["en_US".into()], &["core".into(), "styles".into()]);
    assert!(parses(&info), "{info}");
    assert!(info.contains("[ \"en_US\" ]"));
    assert!(info.contains("[ \"core\", \"styles\" ]"));
}

#[test]
fn resource_module_emitter_parses() {
    let module = emit_resource_module(&ResourceModuleData {
        class_name: "GeneratedResourceModule".into(),
        locales: vec!["en_US".into()],
        bundles: vec!["core".into()],
    });
    assert!(parses(&module), "{module}");
    assert!(module.contains("en_US$core_properties"));
}

/// Stub framework definitions for the loader template's bare inherited
/// references, mirroring the SWC catalog production provisions.
fn loader_stub_symbols() -> flex_compiler_core::SymbolTable {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let dir = std::env::temp_dir().join(format!("flex-gen-stubs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut symbols = flex_compiler_core::SymbolTable::default();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let path = dir.join(file);
            std::fs::write(&path, text).unwrap();
            symbols.define(qname, &path.to_string_lossy());
        }
    }
    symbols
}

#[test]
fn system_manager_loader_analyzes_clean() {
    // Application-root regression pin: the generated SystemManager
    // subclass must pass every `Analyze` pass against the stub
    // framework definitions above (production provisions the real
    // SWC catalog). A strict-method failure here breaks every
    // `<s:Application>` compile at `Analyze1`.
    use flex_compiler_core::{
        AscAdapter, CompileConfig, Driver, NoPreLink, NullBenchmark, Source, SubCompiler,
    };
    let loader = emit_loader(&LoaderData {
        class_name: "_Main_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Main".into(),
        mixins: vec!["_Main_FlexInit".into(), "_Main_Styles".into()],
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts: Vec::new(),
        frames: Vec::new(),
        preloader: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        runtime_dpi_provider_import: None,
        qualified_type_selectors: true,
        is_library: false,
        compatibility_version: None,
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    });
    assert!(parses(&loader), "{loader}");
    let asc = AscAdapter::new();
    let source = Source::inline(
        "_Main_mx_managers_SystemManager.as",
        flex_compiler_core::mime::AS,
        loader,
    );
    let mut benchmark = NullBenchmark;
    let mut symbols = loader_stub_symbols();
    let mut prelink = NoPreLink;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&asc as &dyn SubCompiler],
        &mut benchmark,
    );
    driver
        .compile(vec![source], &mut symbols, &mut prelink)
        .expect("generated loader analyzes clean");
}

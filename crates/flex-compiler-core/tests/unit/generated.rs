//! Generated-unit naming and emitter tests (public API only).
//!
//! Covers the link-name rules and the FlexInit / loader / styles /
//! watcher / bundle-info / resource-module emitters: every output parses.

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
fn naming_matches_reference_shapes() {
    assert_eq!(flex_init_class("HelloWorld"), "_HelloWorld_FlexInit");
    assert_eq!(
        flex_init_source("HelloWorld"),
        "_HelloWorld_FlexInit-generated.as"
    );
    assert_eq!(
        loader_class("HelloWorld", "mx.managers.SystemManager"),
        "_HelloWorld_mx_managers_SystemManager"
    );
    // AS/CSS branch: no leading underscore.
    assert_eq!(
        factory_class("BasicTests", "mx.core:FlexModuleFactory"),
        "BasicTests_mx_core_FlexModuleFactory"
    );
    assert_eq!(styles_class("HelloWorld"), "_HelloWorld_Styles");
    assert_eq!(styles_class("spark_cobalt"), "_spark_cobalt_Styles");
    assert_eq!(
        watcher_setup_class("", "ComboBoxTests"),
        "_ComboBoxTestsWatcherSetupUtil"
    );
    assert_eq!(
        watcher_setup_class("comps", "RectBasic3"),
        "_comps_RectBasic3WatcherSetupUtil"
    );
    // saveGenerated disk rule.
    assert_eq!(
        keep_name("_X_mx_managers_SystemManager.as", true),
        "_X_mx_managers_SystemManager-generated.as"
    );
    assert_eq!(
        keep_name("_X_FlexInit-generated.as", true),
        "_X_FlexInit-generated.as"
    );
    assert_eq!(keep_name("_X_Styles.as", false), "_X_Styles.as");
}

#[test]
fn sanitize_replaces_non_ident_chars() {
    assert_eq!(
        sanitize("mx.managers:SystemManager"),
        "mx_managers_SystemManager"
    );
    assert_eq!(sanitize("a b-c"), "a_b_c");
}

#[test]
fn resource_bundle_scrape_reads_both_quote_styles() {
    let text = "[ResourceBundle(\"core\")] [ResourceBundle('skins')]";
    assert_eq!(scrape_resource_bundles(text), vec!["core", "skins"]);
    assert!(scrape_resource_bundles("no metadata here").is_empty());
}

#[test]
fn mixin_scrape_finds_annotated_class() {
    let text = "[Mixin]\npublic class _X_FlexInit\n{";
    assert_eq!(scrape_mixins(text), vec!["_X_FlexInit"]);
    assert!(scrape_mixins("class Plain {}").is_empty());
}

#[test]
fn root_local_skips_prolog_and_comments() {
    let mxml =
        "<?xml version=\"1.0\"?>\n<!-- hi -->\n<s:Application xmlns:s=\"x\">\n</s:Application>";
    assert_eq!(mxml_root_local(mxml).as_deref(), Some("Application"));
    let vbox = "<mx:VBox xmlns:mx=\"http://www.adobe.com/2006/mxml\"></mx:VBox>";
    assert_eq!(mxml_root_local(vbox).as_deref(), Some("VBox"));
    assert!(mxml_root_local("").is_none());
}

/// Loader-root detection follows the harvested
/// `[Frame(factoryClass=…)]` census value (`TypeTable.getLoaderClass`,
/// `TypeTable.java:654-664`), never the root tag's local name: a
/// renamed superclass carrying the metadata is a loader root, and a
/// plain `Application`-named view without it is not.
#[test]
fn loader_root_follows_frame_factory_metadata() {
    let app = flex_mxml::r#gen::ComponentInfo {
        frame_factory_class: Some("mx.managers.SystemManager".to_string()),
        ..Default::default()
    };
    assert!(is_loader_root(Some(&app)));

    let module = flex_mxml::r#gen::ComponentInfo {
        frame_factory_class: Some("mx.core.FlexModuleFactory".to_string()),
        ..Default::default()
    };
    assert!(is_loader_root(Some(&module)));

    let plain = flex_mxml::r#gen::ComponentInfo::default();
    assert!(!is_loader_root(Some(&plain)));
    assert!(!is_loader_root(None));
}

#[test]
fn flex_init_emitter_parses() {
    let flex_init = emit_flex_init(&FlexInitData {
        class_name: "_HelloWorld_FlexInit".into(),
        effect_triggers: vec![("addedEffect".into(), "added".into())],
        remote_aliases: vec![(
            "mx.collections.ArrayCollection".into(),
            "flex.messaging.io.ArrayCollection".into(),
        )],
        accessibility: vec!["mx.accessibility.UIComponentAccProps".into()],
        inheriting_styles: vec!["color".into(), "kerning".into()],
        compatibility_version: None,
        services: None,
        debug: false,
        main_class: "HelloWorld".into(),
    });
    assert!(parses(&flex_init), "{flex_init}");
    assert!(flex_init.contains("[Mixin]"));
    assert!(flex_init.contains("registerEffectTrigger"));
    assert!(flex_init.contains("registerClassAlias"));
    assert!(flex_init.contains("enableAccessibility"));
}

#[test]
fn flex_init_services_block_emission() {
    let content = "<services-config><services><service id=\"remoting-service\" \
        class=\"flex.messaging.services.RemotingService\"><destination id=\"MyDest\">\
        <channels><channel ref=\"my-amf\"/></channels>\
        <properties><source>MyClass</source></properties></destination></service></services>\
        <channels><channel-definition id=\"my-amf\" class=\"mx.messaging.channels.AMFChannel\">\
        <endpoint url=\"http://localhost:8080/messagebroker/amf\" \
        class=\"flex.messaging.endpoints.AMFEndpoint\"/></channel-definition></channels>\
        </services-config>";
    let services =
        flex_compiler_core::codegen::services_block(content).expect("services document transforms");
    assert_eq!(services.channels, vec!["mx.messaging.channels.AMFChannel"]);
    let expected_xml = "<services>\n\t<service id=\"remoting-service\">\n\t\t<destination \
        id=\"MyDest\">\n\t\t\t<channels>\n\t\t\t\t<channel ref=\"my-amf\"/>\n\t\t\t</channels>\n\
        \t\t</destination>\n\t</service>\n\t<channels>\n\t\t<channel id=\"my-amf\" \
        type=\"mx.messaging.channels.AMFChannel\">\n\t\t\t<endpoint \
        uri=\"http://localhost:8080/messagebroker/amf\"/>\n\t\t\t<properties>\n\t\t\t</properties>\n\
        \t\t</channel>\n\t</channels>\n</services>";
    assert_eq!(services.xml, expected_xml);
    let flex_init = emit_flex_init(&FlexInitData {
        class_name: "_HelloWorld_FlexInit".into(),
        services: Some(services),
        ..FlexInitData::default()
    });
    assert!(parses(&flex_init), "{flex_init}");
    assert!(flex_init.contains("import mx.messaging.config.ServerConfig;"));
    assert!(flex_init.contains("import mx.messaging.channels.AMFChannel;"));
    assert!(flex_init.contains("ServerConfig.xml ="));
    assert!(
        flex_init.contains("private static var mx_messaging_channels_AMFChannel_ref:AMFChannel;")
    );
    // Absent services: no block at all (v08 shape).
    let plain = emit_flex_init(&FlexInitData {
        class_name: "_HelloWorld_FlexInit".into(),
        ..FlexInitData::default()
    });
    assert!(!plain.contains("ServerConfig"), "{plain}");
    assert!(flex_compiler_core::codegen::services_block("<other/>").is_none());
}

#[test]
fn loader_emitter_parses() {
    let loader = emit_loader(&LoaderData {
        class_name: "_HelloWorld_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "HelloWorld".into(),
        mixins: vec!["_HelloWorld_FlexInit".into(), "_HelloWorld_Styles".into()],
        locales: vec!["en_US".into()],
        resource_bundles: vec!["core".into()],
        fonts: Vec::new(),
        frames: vec![FrameInfo::new("Frame1", vec!["A".into()])],
        preloader: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        runtime_dpi_provider_import: Some("com.rsl.MyDPI33".into()),
        qualified_type_selectors: true,
        is_library: false,
        compatibility_version: Some("4.16.0".into()),
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    });
    assert!(parses(&loader), "{loader}");
    assert!(loader.contains("frames: {\"Frame1\":\"A\"}"));
    let base = loader.find("import mx.managers.SystemManager;").unwrap();
    let dpi = loader.find("import com.rsl.MyDPI33;").unwrap();
    let pre = loader
        .find("import mx.preloaders.SparkDownloadProgressBar;")
        .unwrap();
    assert!(base < dpi && dpi < pre, "{loader}");
    assert!(
        loader.contains("runtimeDPIProvider: com.rsl.MyDPI33\n"),
        "{loader}"
    );
}

#[test]
fn styles_body_legacy_gate_selects_template() {
    // Compatibility < 4.0 (unqualified selectors) selects the Flex 3
    // legacy Styles body; Flex 4+ emits the advanced template.
    use std::collections::{HashMap, HashSet};
    let sheet_text = "@namespace s \"library://ns.adobe.com/flex/spark\";\n\
                      s|Button { skinClass: ClassReference(\"spark.skins.spark.ButtonSkin\"); }";
    let sheets = vec![(
        "/x/spark.swc".to_string(),
        sheet_text.to_string(),
        Vec::new(),
        1,
    )];
    let mut manifest: HashMap<(String, String), String> = HashMap::new();
    manifest.insert(
        (
            "library://ns.adobe.com/flex/spark".to_string(),
            "Button".to_string(),
        ),
        "spark.components.Button".to_string(),
    );
    let reachable: HashSet<String> = ["spark.components.Button".to_string()]
        .into_iter()
        .collect();
    let make = |advanced: bool| {
        flex_compiler_core::codegen::styles_body(&flex_compiler_core::codegen::StyleBodyInput {
            class_name: "_App_Styles",
            sheets: &sheets,
            manifest: &manifest,
            reachable: &reachable,
            advanced,
        })
        .code
    };
    let legacy = make(false);
    assert!(
        legacy.contains("getStyleDeclaration(\"Button\")"),
        "{legacy}"
    );
    assert!(!legacy.contains("spark_components_Button"), "{legacy}");
    assert!(
        legacy.contains("import spark.skins.spark.ButtonSkin;"),
        "{legacy}"
    );
    assert!(
        legacy.contains("new CSSStyleDeclaration(null, styleManager)"),
        "{legacy}"
    );
    assert!(!legacy.contains("CSSSelector"), "{legacy}");
    let advanced = make(true);
    assert!(advanced.contains("CSSSelector"), "{advanced}");
    assert!(
        advanced.contains("import spark.skins.spark.ButtonSkin;"),
        "{advanced}"
    );
}

#[test]
fn styles_emitter_parses() {
    let styles = emit_styles(&StylesData {
        class_name: "_BasicTests_Styles".into(),
        embeds: vec![EmbedAsset {
            prop: "_embed_css_x".into(),
            attrs: vec![("symbol".into(), "s".into())],
            is_font: false,
        }],
        inheriting_styles: Vec::new(),
    });
    assert!(parses(&styles), "{styles}");
}

#[test]
fn watcher_emitter_parses() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_ComboBoxTestsWatcherSetupUtil".into(),
        main_class: "ComboBoxTests".into(),
        chains: None,
    });
    assert!(parses(&watcher), "{watcher}");
}

#[test]
fn watcher_chain_emitter_parses() {
    let watcher = emit_watcher_setup_util(&WatcherData {
        class_name: "_MainWatcherSetupUtil".into(),
        main_class: "Main".into(),
        chains: Some(vec![(
            0,
            vec!["m1@propertyChange".into(), "name@change,textChanged".into()],
        )]),
    });
    assert!(parses(&watcher), "{watcher}");
    assert!(watcher.contains("watchers[0] = new mx.binding.PropertyWatcher(\"m1\""));
    assert!(watcher.contains("watchers[0].updateParent(target);"));
    assert!(watcher.contains("watchers[0].addChild(watchers[1]);"));
    assert!(watcher.contains("{change: true, textChanged: true}"));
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

//! Generated-unit naming and emitter tests (public API only).
//!
//! Covers the link-name rules and the FlexInit / loader / styles /
//! watcher / bundle-info / resource-module emitters: every output parses.

use flex_compiler_core::codegen::{
    EmbedAsset, FlexInitData, FrameInfo, LoaderData, LoaderKind, StylesData, WatcherData,
    emit_flex_init, emit_loader, emit_styles, emit_watcher_setup_util, factory_class,
    flex_init_class, flex_init_source, is_loader_root, keep_name, loader_class, mxml_root_local,
    sanitize, scrape_mixins, scrape_resource_bundles, styles_class, watcher_setup_class,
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
        external_resource_bundles: Vec::new(),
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
    // Content membership, not layout: element/attribute order and
    // whitespace of the transformed `<services>` document are not a
    // contract; the configured ids, channel type and endpoint uri
    // must be carried, and input-only shapes must not leak through.
    for want in [
        "remoting-service",
        "MyDest",
        "my-amf",
        "mx.messaging.channels.AMFChannel",
        "http://localhost:8080/messagebroker/amf",
    ] {
        assert!(services.xml.contains(want), "{want} in:\n{}", services.xml);
    }
    assert!(
        !services.xml.contains("channel-definition"),
        "{}",
        services.xml
    );
    assert!(
        !services.xml.contains("MyClass"),
        "source dropped: {}",
        services.xml
    );
    let flex_init = emit_flex_init(&FlexInitData {
        class_name: "_HelloWorld_FlexInit".into(),
        services: Some(services),
        ..FlexInitData::default()
    });
    assert!(parses(&flex_init), "{flex_init}");
    assert!(flex_init.contains("import mx.messaging.config.ServerConfig;"));
    assert!(flex_init.contains("import mx.messaging.channels.AMFChannel;"));
    // Services wiring by membership: the config assignment and the
    // channel-class reference are present (declaration layout is not
    // pinned).
    assert!(flex_init.contains("ServerConfig.xml"), "{flex_init}");
    assert!(flex_init.contains("AMFChannel"), "{flex_init}");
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
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: true,
        is_library: false,
        compatibility_version: Some("4.16.0".into()),
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    });
    assert!(parses(&loader), "{loader}");
    assert!(loader.contains("frames: {\"Frame1\": \"A\"}"));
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

/// Watcher roots and per-segment events follow creation/source
/// order (not a hash-bucket walk): reversing the input reverses
/// both, with membership preserved. Watchers register by id/event
/// name, so order is not behavioral.
#[test]
fn watcher_roots_and_events_follow_creation_order() {
    let emit = |chains: Vec<(usize, Vec<String>)>| {
        emit_watcher_setup_util(&WatcherData {
            class_name: "_MainWatcherSetupUtil".into(),
            main_class: "Main".into(),
            chains: Some(chains),
        })
    };
    let forward = emit(vec![
        (0, vec!["zeta@propertyChange".into()]),
        (1, vec!["alpha@change,textChanged".into()]),
    ]);
    assert!(parses(&forward), "{forward}");
    let reversed = emit(vec![
        (1, vec!["alpha@textChanged,change".into()]),
        (0, vec!["zeta@propertyChange".into()]),
    ]);
    assert!(parses(&reversed), "{reversed}");
    // (text, watcher id, root name, events object) in creation order.
    let cases = [
        (&forward, 0, "zeta", "{propertyChange: true}"),
        (&forward, 1, "alpha", "{change: true, textChanged: true}"),
        (&reversed, 0, "alpha", "{textChanged: true, change: true}"),
        (&reversed, 1, "zeta", "{propertyChange: true}"),
    ];
    for (text, id, name, events) in cases {
        let needle = format!("watchers[{id}] = new mx.binding.PropertyWatcher(\"{name}\"");
        assert!(text.contains(&needle), "{needle} in:\n{text}");
        assert!(text.contains(events), "{events} in:\n{text}");
    }
    // Membership is unchanged by the permutation (same constructions modulo ids).
    for name in ["\"alpha\"", "\"zeta\""] {
        assert_eq!(
            forward.matches(name).count(),
            reversed.matches(name).count()
        );
    }
}

#[test]
fn services_harvest_roots_cover_flexinit_imports() {
    // The generated FlexInit is in the reference inventory before the
    // loader lists are computed (`PreLink.java:888-889,1014,848-857`),
    // so its services imports seed the SWC metadata harvest: the
    // ServerConfig import plus every configured channel class.
    let content = "<services-config><services><service id=\"s\">\
        <destination id=\"d\"><channels><channel ref=\"c\"/></channels>\
        </destination></service></services><channels>\
        <channel-definition id=\"c\" class=\"mx.messaging.channels.AMFChannel\">\
        <endpoint url=\"http://localhost:8080/amf\"/></channel-definition>\
        </channels></services-config>";
    let services =
        flex_compiler_core::codegen::services_block(content).expect("services document transforms");
    assert_eq!(
        flex_compiler_core::codegen::services_harvest_roots(&services),
        [
            "mx.messaging.config.ServerConfig",
            "mx.messaging.channels.AMFChannel",
        ]
    );
}

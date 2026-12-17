//! Generated-loader import gating (public API only): FlexVersion
//! presence and unqualified-selectors StyleManager imports.

use flex_compiler_core::codegen::{
    LoaderData, LoaderKind, LoaderRsl, PreLinkConfig, emit_loader, rsl_application_domain,
};

fn parses(code: &str) -> bool {
    asc_frontend::parser::parse(code).is_ok()
}

#[test]
fn loader_flex_version_import_gated_on_compat_version() {
    // Java emits `import mx.core.FlexVersion;` only when a
    // compatibility version string is set.
    let mut data = LoaderData {
        class_name: "_Main_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Main".into(),
        mixins: Vec::new(),
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts: Vec::new(),
        frames: Vec::new(),
        preloader: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: true,
        is_library: false,
        compatibility_version: None,
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    };
    let without = emit_loader(&data);
    assert!(
        !without.contains("import mx.core.FlexVersion;"),
        "{without}"
    );
    data.compatibility_version = Some("3.0.0".into());
    let with = emit_loader(&data);
    assert!(with.contains("import mx.core.FlexVersion;\n"), "{with}");
    assert!(parses(&with), "{with}");
}

#[test]
fn loader_unqualified_selectors_import_style_manager() {
    // Compat < 4.0 (!qualifiedTypeSelectors): Java imports
    // StyleManager + mx_internal between FlexVersion and the base
    // import (ref compat30 SystemManager header).
    let data = LoaderData {
        class_name: "_Main_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Main".into(),
        mixins: Vec::new(),
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts: Vec::new(),
        frames: Vec::new(),
        preloader: Some("mx.preloaders.DownloadProgressBar".into()),
        preloader_import: Some("mx.preloaders.DownloadProgressBar".into()),
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: false,
        is_library: false,
        compatibility_version: Some("3.0.0".into()),
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    };
    let loader = emit_loader(&data);
    assert!(
        loader.contains(
            "import mx.core.FlexVersion;\nimport mx.styles.StyleManager;\nimport mx.core.mx_internal;\nimport mx.managers.SystemManager;\n"
        ),
        "{loader}"
    );
    assert!(parses(&loader), "{loader}");
}

#[test]
fn sprite_factory_shape_matches_library_ref() {
    // CompcPreLink library root with fonts: Sprite-base factory
    // (retained ref libfont unit shape): extends Sprite, stub
    // interface methods, Event.COMPLETE font registration, minimal
    // info() (currentDomain + fonts only), no override keywords.
    let data = LoaderData {
        class_name: "_bfd95014315f055ac21d28977b3861acefffa1fb60d6f2872258577f096a8eb8_mx_core_FlexModuleFactory".into(),
        kind: LoaderKind::SpriteFactory,
        main_class: "Main".into(),
        mixins: Vec::new(),
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts: vec![flex_mxml::r#gen::FontFaceInfo {
            family: "MfFace".into(),
            bold: false,
            italic: false,
        }],
        frames: Vec::new(),
        preloader: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: true,
        is_library: true,
        compatibility_version: Some("4.16.0".into()),
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    };
    let code = emit_loader(&data);
    assert!(parses(&code), "{code}");
    assert!(
        code.starts_with("package\n{\nimport flash.events.Event\n"),
        "{code}"
    );
    assert!(
        code.contains("extends flash.display.Sprite implements IFlexModuleFactory, ISWFContext"),
        "{code}"
    );
    assert!(code.contains("import flash.display.Sprite;\n"), "{code}");
    assert!(!code.contains("override"), "{code}");
    assert!(
        code.contains(
            "this.root.loaderInfo.addEventListener(Event.COMPLETE, RSLRootCompleteListener);"
        ),
        "{code}"
    );
    assert!(
        code.contains("private function RSLRootCompleteListener(event:Event):void"),
        "{code}"
    );
    assert!(
        code.contains("EmbeddedFontRegistry.registerFonts(info()[\"fonts\"], this)\n"),
        "{code}"
    );
    assert!(!code.contains("mainClassName: \""), "{code}");
    assert!(!code.contains("compiledLocales"), "{code}");
    assert!(code.contains("public function getImplementation(interfaceName:String):Object\n    {\n        return null;\n    }"), "{code}");
    assert!(
        code.contains(
            "public function addPreloadedRSL(loaderInfo:LoaderInfo, rsl:Vector.<RSLData>):void"
        ),
        "{code}"
    );
}

#[test]
fn loader_event_import_library_with_fonts_only() {
    // Java codegenEventImport: library compiles with fonts emit a
    // leading `import flash.events.Event` (no semicolon) before the
    // fixed imports; app compiles and font-less libraries do not.
    let make = |is_library: bool, fonts: Vec<flex_mxml::r#gen::FontFaceInfo>| LoaderData {
        class_name: "_Main_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Main".into(),
        mixins: Vec::new(),
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts,
        frames: Vec::new(),
        preloader: None,
        preloader_import: None,
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: true,
        is_library,
        compatibility_version: None,
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    };
    let font = flex_mxml::r#gen::FontFaceInfo {
        family: "MfFace".into(),
        bold: false,
        italic: false,
    };
    let lib_fonts = emit_loader(&make(true, vec![font.clone()]));
    assert!(
        lib_fonts.contains("import flash.events.Event\nimport flash.display.LoaderInfo;\n"),
        "{lib_fonts}"
    );
    let lib_bare = emit_loader(&make(true, Vec::new()));
    assert!(!lib_bare.contains("flash.events.Event"), "{lib_bare}");
    let app_fonts = emit_loader(&make(false, vec![font]));
    assert!(!app_fonts.contains("flash.events.Event"), "{app_fonts}");
}

#[test]
fn loader_emitter_with_fonts() {
    let loader = emit_loader(&LoaderData {
        class_name: "_Main_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Main".into(),
        mixins: vec!["_Main_FlexInit".into(), "_Main_Styles".into()],
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts: vec![flex_mxml::r#gen::FontFaceInfo {
            family: "MfFace".into(),
            bold: false,
            italic: false,
        }],
        frames: Vec::new(),
        preloader: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        runtime_dpi_provider_import: None,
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
    assert!(loader.contains("import mx.core.EmbeddedFontRegistry;"));
    assert!(loader.contains("import mx.core.Singleton;"));
    assert!(loader.contains("Singleton.registerClass(\"mx.core::IEmbeddedFontRegistry\","));
    assert!(loader.contains("EmbeddedFontRegistry.registerFonts(info()[\"fonts\"], this);"));
    assert!(loader.contains(
        "fonts: {\"MfFace\": {regular: true, bold: false, italic: false, boldItalic: false}}"
    ));
}

#[test]
fn factory_emitter_parses_without_preloader() {
    let factory = emit_loader(&LoaderData {
        class_name: "BasicTests_mx_core_FlexModuleFactory".into(),
        kind: LoaderKind::ModuleFactory,
        main_class: "BasicTests".into(),
        mixins: vec!["_BasicTests_Styles".into()],
        locales: vec!["en_US".into()],
        resource_bundles: vec!["core".into()],
        fonts: Vec::new(),
        frames: Vec::new(),
        preloader: None,
        preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: true,
        is_library: false,
        compatibility_version: Some("4.16.0".into()),
        cd_rsls: Vec::new(),
        placeholder_rsls: vec![vec![LoaderRsl {
            url: "http://example0.com/r/libRsl.swf".into(),
            policy_file_url: String::new(),
            digest: "0e76752588043c852f324466c6f103d9198f1db10a67be5d9310632592c42f07".into(),
            signed: false,
            application_domain: "default".into(),
        }]],
        rsls: vec!["http://cdn61.example.com/a.swf".into()],
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    });
    assert!(parses(&factory), "{factory}");
    // No preloader configured: none emitted (the preloader import
    // itself is still carried).
    assert!(!factory.contains("preloader:"), "{factory}");
    // Content membership, not emitted-source layout: configured
    // imports, mixin, RSL type and urls/digest are carried exactly
    // once; the empty cdRsls list contributes no entry.
    for want in [
        "import mx.preloaders.SparkDownloadProgressBar;",
        "_BasicTests_Styles",
        "CrossDomainRSLItem",
        "http://example0.com/r/libRsl.swf",
        "0e76752588043c852f324466c6f103d9198f1db10a67be5d9310632592c42f07",
        "http://cdn61.example.com/a.swf",
    ] {
        assert!(factory.contains(want), "{want} in:\n{factory}");
    }
    assert_eq!(
        factory.matches("http://example0.com/r/libRsl.swf").count(),
        1,
        "{factory}"
    );
    assert_eq!(factory.matches("new RSLData(").count(), 1, "{factory}");
}

/// Java `getApplicationDomain(swcPath)`
/// (`RuntimeSharedLibrarySettingsConfiguration.java:189-206`): a configured
/// override wins for its SWC; every other SWC (and an empty map) yields
/// `ApplicationDomainTarget.DEFAULT` = `"default"` (line 157).
#[test]
fn rsl_domain_override_matches_swc_path_else_default() {
    let mut config = PreLinkConfig::default();
    assert_eq!(
        rsl_application_domain(&config, "libs/framework.swc"),
        "default"
    );

    config.rsl_application_domains = vec![
        ("libs/framework.swc".into(), "top-level".into()),
        ("libs/rpc.swc".into(), "current".into()),
    ];
    assert_eq!(
        rsl_application_domain(&config, "libs/framework.swc"),
        "top-level"
    );
    assert_eq!(rsl_application_domain(&config, "libs/rpc.swc"), "current");
    assert_eq!(rsl_application_domain(&config, "libs/other.swc"), "default");
}

/// The last `RSLData` argument is emitted from the resolved domain
/// (`PreLink.java:1503`), not a hardcoded `"default"`.
#[test]
fn emitted_rsldata_uses_resolved_application_domain() {
    let loader = emit_loader(&LoaderData {
        class_name: "_Main_mx_managers_SystemManager".into(),
        kind: LoaderKind::SystemManager,
        main_class: "Main".into(),
        mixins: Vec::new(),
        locales: vec!["en_US".into()],
        resource_bundles: Vec::new(),
        fonts: Vec::new(),
        frames: Vec::new(),
        preloader: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        preloader_import: Some("mx.preloaders.SparkDownloadProgressBar".into()),
        runtime_dpi_provider_import: None,
        splash_screen_image: None,
        splash_screen_image_embed_name: None,
        splash_screen_image_embed_var: None,
        qualified_type_selectors: true,
        is_library: false,
        compatibility_version: Some("4.16.0".into()),
        cd_rsls: vec![vec![LoaderRsl {
            url: "http://example.com/r/parent.swf".into(),
            policy_file_url: String::new(),
            digest: "abc123".into(),
            signed: true,
            application_domain: "parent".into(),
        }]],
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::codegen::LoaderDefaults::default(),
    });
    assert!(parses(&loader), "{loader}");
    assert!(
        loader.contains("\"SHA-256\", true, true, \"parent\")"),
        "expected configured domain, got:\n{loader}"
    );
    assert!(!loader.contains("\"SHA-256\", true, true, \"default\")"));
}

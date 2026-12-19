//! `PreLink` codegen deltas (FLEX-76): compatibility call, RSL
//! complete-listener gating, preloader resolution, external resource
//! bundles, and version-suffixed style defaults. Java citations in
//! each test refer to `flex2/tools/PreLink.java` unless noted.

use flex_compiler_core::codegen::{
    FlexInitData, LoaderData, LoaderKind, emit_flex_init, emit_loader, get_preloader_class,
    select_defaults_css,
};
use flex_compiler_core::prelink::external_resource_bundles;

fn parses(code: &str) -> bool {
    asc_frontend::parser::parse(code).is_ok()
}

fn loader_data(kind: LoaderKind, fonts: Vec<flex_mxml::r#gen::FontFaceInfo>) -> LoaderData {
    LoaderData {
        resource_bundles: Vec::new(),
        mixins: Vec::new(),
        class_name: "_Main_mx_managers_SystemManager".into(),
        kind,
        main_class: "Main".into(),
        locales: vec!["en_US".into()],
        fonts,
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
    }
}

/// `PreLink.codegenCompatibilityCall` (`PreLink.java:1810-1825`): the
/// assignment is empty when the compatibility version is the current
/// version (`MxmlConfiguration.CURRENT_VERSION` = 4.16.1,
/// `common/MxmlConfiguration.java:49,68`) or unset. The FlexVersion
/// import follows the string only (`PreLink.java:2060-2063`), so the
/// current version still imports.
#[test]
fn compatibility_call_omitted_for_current_version() {
    let mut data = loader_data(LoaderKind::SystemManager, Vec::new());
    data.compatibility_version = Some("4.16.1".into());
    let code = emit_loader(&data);
    assert!(parses(&code), "{code}");
    assert!(code.contains("import mx.core.FlexVersion;\n"), "{code}");
    assert!(
        !code.contains("FlexVersion.compatibilityVersionString ="),
        "{code}"
    );
    // Default version (4.16.0) still emits both import and assignment.
    data.compatibility_version = Some("4.16.0".into());
    let code = emit_loader(&data);
    assert!(
        code.contains("FlexVersion.compatibilityVersionString = \"4.16.0\";"),
        "{code}"
    );
    // Unset: neither import nor assignment.
    data.compatibility_version = None;
    let code = emit_loader(&data);
    assert!(!code.contains("FlexVersion"), "{code}");
}

/// `PreLink.codegenAddRslCompleteListener` (`PreLink.java:2293-2305`)
/// and `codegenRslCompleteListener` (`PreLink.java:2316-2332`): both
/// pieces are empty unless the compile is a library compile with
/// fonts. The sprite factory must omit the listener registration and
/// its handler in the font-less arm.
#[test]
fn sprite_factory_rsl_listener_gated_on_library_with_fonts() {
    let bare = emit_loader(&loader_data(LoaderKind::SpriteFactory, Vec::new()));
    assert!(parses(&bare), "{bare}");
    assert!(
        !bare.contains("addEventListener(Event.COMPLETE, RSLRootCompleteListener)"),
        "{bare}"
    );
    assert!(!bare.contains("function RSLRootCompleteListener"), "{bare}");
    let font = flex_mxml::r#gen::FontFaceInfo {
        family: "MfFace".into(),
        bold: false,
        italic: false,
    };
    let with_fonts = emit_loader(&loader_data(LoaderKind::SpriteFactory, vec![font]));
    assert!(
        with_fonts.contains("addEventListener(Event.COMPLETE, RSLRootCompleteListener)"),
        "{with_fonts}"
    );
    assert!(
        with_fonts.contains("function RSLRootCompleteListener"),
        "{with_fonts}"
    );
}

/// `PreLink.codegenImports` (PreLink.java:2088-2094): a class-valued
/// `splashScreenImage` root attribute is imported after the
/// preloader import in both loader shapes; the application loader's
/// `info()` carries it as an unquoted class entry
/// (`codegenInfo`, PreLink.java:2221-2222).
#[test]
fn splash_screen_image_import_and_info_entry() {
    let mut data = loader_data(LoaderKind::SystemManager, Vec::new());
    data.splash_screen_image = Some("com.example.Splash".into());
    let code = emit_loader(&data);
    assert!(parses(&code), "{code}");
    let preloader = code
        .find("import mx.preloaders.SparkDownloadProgressBar;")
        .unwrap();
    let splash = code.find("import com.example.Splash;").unwrap();
    assert!(preloader < splash, "{code}");
    assert!(
        code.contains("splashScreenImage: com.example.Splash"),
        "{code}"
    );

    let mut sprite = loader_data(LoaderKind::SpriteFactory, Vec::new());
    sprite.splash_screen_image = Some("com.example.Splash".into());
    let code = emit_loader(&sprite);
    assert!(parses(&code), "{code}");
    assert!(code.contains("import com.example.Splash;"), "{code}");
}

/// `@Embed`-valued `splashScreenImage` (DocumentBuilder.java:
/// 1304-1324): the loader carries the `codegenEmbedVar` static
/// carrier after `create()` (PreLink.java:1906,2153-2160), `info()`
/// names it unquoted (PreLink.java:2219-2220), and the class import
/// is suppressed (PreLink.java:2088-2094).
#[test]
fn splash_screen_image_embed_var_and_info_entry() {
    let mut data = loader_data(LoaderKind::SystemManager, Vec::new());
    data.splash_screen_image_embed_name = Some("_embed_mxml_assets_pic_jpg_123".into());
    data.splash_screen_image_embed_var = Some(
        "    [Embed(source=\"assets/pic.jpg\")]\n    private static var _embed_mxml_assets_pic_jpg_123:Class;\n"
            .into(),
    );
    // Even a stray class value must not be imported (the embed arm
    // owns the attribute in Java).
    data.splash_screen_image = Some("com.example.Splash".into());
    let code = emit_loader(&data);
    assert!(parses(&code), "{code}");
    assert!(!code.contains("import com.example.Splash;"), "{code}");
    let create_end = code.find("return instance;").unwrap();
    let var_at = code
        .find("private static var _embed_mxml_assets_pic_jpg_123:Class;")
        .unwrap();
    let info_at = code.find("private var _info:Object;").unwrap();
    assert!(create_end < var_at && var_at < info_at, "{code}");
    assert!(
        code.contains("splashScreenImage: _embed_mxml_assets_pic_jpg_123"),
        "{code}"
    );
}

/// `PreLink.getPreloaderClass` (PreLink.java:2110-2129): root attribute
/// wins, then the trimmed configured preloader (empty selects none),
/// then the version default.
#[test]
fn get_preloader_class_precedence_and_version_default() {
    let pick = |root: Option<&str>, configured: Option<&str>, version: Option<&str>| {
        get_preloader_class(root, configured, version)
    };
    assert_eq!(
        pick(Some("com.Root"), Some("com.Config"), Some("3.0.0")).as_deref(),
        Some("com.Root")
    );
    assert_eq!(
        pick(None, Some("  com.Config  "), Some("3.0.0")).as_deref(),
        Some("com.Config")
    );
    assert_eq!(pick(None, Some("   "), Some("4.16.0")), None);
    assert_eq!(
        pick(None, None, Some("3.0.0")).as_deref(),
        Some("mx.preloaders.DownloadProgressBar")
    );
    assert_eq!(
        pick(None, None, Some("4.0.0")).as_deref(),
        Some("mx.preloaders.SparkDownloadProgressBar")
    );
    assert_eq!(
        pick(None, None, None).as_deref(),
        Some("mx.preloaders.SparkDownloadProgressBar")
    );
}

/// `PreLink.locateStyleDefaults` entry pick (PreLink.java:312-337):
/// the version-suffixed sheet wins when present, `defaults.css` is
/// the fallback.
#[test]
fn select_defaults_css_prefers_versioned_entry() {
    let entries = vec!["defaults.css".to_string(), "defaults-3.0.0.css".to_string()];
    assert_eq!(
        select_defaults_css(&entries, Some("3.0.0")).as_deref(),
        Some("defaults-3.0.0.css")
    );
    assert_eq!(
        select_defaults_css(&entries, Some("4.16.0")).as_deref(),
        Some("defaults.css")
    );
    assert_eq!(
        select_defaults_css(&entries, None).as_deref(),
        Some("defaults.css")
    );
    let versioned_only = vec!["defaults-4.0.0.css".to_string()];
    assert_eq!(
        select_defaults_css(&versioned_only, Some("4.0.0")).as_deref(),
        Some("defaults-4.0.0.css")
    );
    assert_eq!(select_defaults_css(&versioned_only, Some("3.0.0")), None);
}

fn bundle_unit(definitions: &[&str], history: &[&str]) -> flex_compiler_core::CompilationUnit {
    flex_compiler_core::CompilationUnit {
        source_name: "Synthetic.as".into(),
        unit_id: None,
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: flex_compiler_core::Workflow::default(),
        context: flex_compiler_core::CompilerContext::default(),
        assets: flex_compiler_core::Assets {
            resource_bundle_history: history
                .iter()
                .map(|h| flex_ids::QName::from_parts("", h))
                .collect(),
            ..flex_compiler_core::Assets::default()
        },
        defs: flex_compiler_core::Defs {
            list: definitions
                .iter()
                .map(|d| {
                    flex_compiler_core::Definition::new(
                        flex_ids::QName::parse_any(d),
                        flex_compiler_core::DefKind::TopLevel,
                        None,
                    )
                })
                .collect(),
            ..flex_compiler_core::Defs::default()
        },
        deps: flex_compiler_core::Deps::default(),
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        diags: flex_compiler_core::Diags::default(),
        mxml_components: Vec::new(),
        parse_probes: Vec::new(),
        generated: flex_compiler_core::GeneratedArtifact::new(
            flex_compiler_core::GeneratedKind::None,
        ),
        file_private_rank: None,
        file_includes: Vec::new(),
    }
}

/// `PreLink.processResourceBundleNames` (PreLink.java:848-865): only
/// units whose first definition is an extern contribute their bundle
/// history to the external set (sorted); the FlexInit emitter writes
/// them as `[ResourceBundle]` metadata before `[Mixin]`
/// (PreLink.java:891,2017-2032).
#[test]
fn external_bundles_harvest_and_flex_init_metadata() {
    let units = vec![
        bundle_unit(&["com.acme.Foo"], &["styles", "core"]),
        bundle_unit(&["Main"], &["core", "extras"]),
        bundle_unit(&["com.acme:Bar"], &["rpc"]),
    ];
    let externals = external_resource_bundles(
        &units,
        &["com.acme.Foo".to_string(), "com.acme.Bar".to_string()],
    );
    assert_eq!(
        externals,
        vec!["core".to_string(), "rpc".to_string(), "styles".to_string()]
    );

    let flex_init = emit_flex_init(&FlexInitData {
        class_name: "_Main_FlexInit".into(),
        external_resource_bundles: externals,
        ..FlexInitData::default()
    });
    assert!(parses(&flex_init), "{flex_init}");
    let core_at = flex_init.find("[ResourceBundle(\"core\")]").unwrap();
    let rpc_at = flex_init.find("[ResourceBundle(\"rpc\")]").unwrap();
    let styles_at = flex_init.find("[ResourceBundle(\"styles\")]").unwrap();
    let mixin_at = flex_init.find("[Mixin]").unwrap();
    assert!(
        core_at < rpc_at && rpc_at < styles_at && styles_at < mixin_at,
        "{flex_init}"
    );
    let plain = emit_flex_init(&FlexInitData {
        class_name: "_Main_FlexInit".into(),
        ..FlexInitData::default()
    });
    assert!(!plain.contains("[ResourceBundle("), "{plain}");
}

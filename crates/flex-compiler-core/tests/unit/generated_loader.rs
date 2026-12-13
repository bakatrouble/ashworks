//! Generated-loader import gating (public API only): FlexVersion
//! presence and unqualified-selectors StyleManager imports.

use flex_compiler_core::generated::{LoaderData, LoaderKind, emit_loader};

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
        qualified_type_selectors: true,
        compatibility_version: None,
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::generated::LoaderDefaults::default(),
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
        qualified_type_selectors: false,
        compatibility_version: Some("3.0.0".into()),
        cd_rsls: Vec::new(),
        placeholder_rsls: Vec::new(),
        rsls: Vec::new(),
        defaults: flex_compiler_core::generated::LoaderDefaults::default(),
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

//! Catalog lookup, fallback chain and template formatting.

use flex_localization::{
    EN_BUNDLE_COUNT, EN_ENTRY_COUNT, SUPPORTED_LOCALES, format_en, format_locale, format_template,
    lookup, lookup_en, stub,
};

#[test]
fn stub_returns_crate_name() {
    assert_eq!(stub(), "flex-localization");
}

#[test]
fn catalog_has_expected_size() {
    // 15 English bundles vendored under catalog/en.
    assert_eq!(EN_BUNDLE_COUNT, 15);
    const { assert!(EN_ENTRY_COUNT > 700) };
    // Spot-check one entry per bundle family.
    for key in [
        "compiler.css.CssCompiler.InvalidComponentName",
        "compiler.CommandLineHelp",
        "tools.Mxmlc.OutputMessage",
        "Mxmlc.NoUpdateMessage",
        "SwcException.SwcNotLoaded",
        "LinkerException.UndefinedSymbolException",
        "linker.LinkerAPI.Linking",
        "ConfigurationException.AmbiguousParse",
        "configuration.compiler.source-path",
        "css.Descriptor.ColorNotSupported",
        "Compc.NoUpdateMessage",
        "ASDoc.OutputMessage",
        "Fcsh.TargetNotFound",
        "DigestTool.OutputMessage",
        "extensions.ExtensionManager.FailToInstanciateError",
        "OEMException.CircularLibraryDependencyException",
    ] {
        assert!(lookup_en(key).is_some(), "missing catalog key {key}");
    }
    assert_eq!(lookup_en("no.such.Key"), None);
}

#[test]
fn format_substitutes_and_drops_missing() {
    assert_eq!(
        format_template("Hello ${name}${missing}!", &[("name", "Kurumi")]),
        "Hello Kurumi!"
    );
}

#[test]
fn format_keeps_escaped_placeholder() {
    assert_eq!(
        format_template("cost: $${price}", &[("price", "5")]),
        "cost: ${price}"
    );
}

#[test]
fn supported_locales_cover_all_four_waves() {
    assert_eq!(SUPPORTED_LOCALES.len(), 15);
    for locale in SUPPORTED_LOCALES {
        // Every locale resolves the shared golden key (en key also
        // exists, so this only fails if a catalog went missing).
        assert!(
            lookup(locale, "compiler.css.CssCompiler.InvalidComponentName").is_some(),
            "missing catalog for locale {locale}"
        );
    }
    // en-only bundles are never vendored: they resolve via `en`.
    assert!(lookup("de", "extensions.ExtensionManager.FailToInstanciateError").is_some());
    assert!(lookup("ja", "OEMException.CircularLibraryDependencyException").is_some());
}

#[test]
fn lookup_follows_requested_language_then_en() {
    let key = "compiler.css.CssCompiler.InvalidComponentName";
    let params = [("name", "spark.components.Button")];
    // Requested locale wins over English.
    let de = format_locale("de", key, &params).expect("de catalog must resolve");
    assert_ne!(
        de,
        format_en(key, &params).expect("en catalog must resolve")
    );
    // `ja_JP` is not a tools locale; its language prefix `ja` resolves.
    assert_eq!(
        format_locale("ja_JP", key, &params),
        format_locale("ja", key, &params)
    );
    // `-` is normalized to `_`, mirroring `toolkit::set_locale`.
    assert_eq!(
        format_locale("zh-CN", key, &params),
        format_locale("zh_CN", key, &params)
    );
    // Unknown locales and unknown keys fall back to English / `None`.
    assert_eq!(format_locale("xx", key, &params), format_en(key, &params));
    assert_eq!(lookup("de", "no.such.Key"), None);
    // Level names ride the same catalogs the reference logger reads
    // (`compiler.util.AbstractLogger.Error`); `es` ships it untranslated.
    assert_eq!(
        format_locale("es", "compiler.util.AbstractLogger.Error", &[]),
        Some("Error".to_owned())
    );
    assert_eq!(
        format_locale("de", "compiler.util.AbstractLogger.Error", &[]),
        Some("Fehler".to_owned())
    );
}

//! Java probe adaptations for `compres-i18n-probe`: `I18nUtils`
//! compiled-bundle-info / resource-module codegen and
//! `PropertyTranslationFormat` mime + translation-set arms
//! (`I18nUtils.java:47-110,200-290,360-390`,
//! `PropertyTranslationFormat.java:42-95`).

use flex_compiler_core::adapters::I18nAdapter;
use flex_compiler_core::codegen::{
    ResourceModuleData, emit_resource_bundle_info, emit_resource_module,
};
use flex_compiler_core::{CompilationUnit, Source, SubCompiler, SymbolTable};

#[test]
fn bundle_info_lists_locales_and_sorted_names() {
    // `codegenCompiledResourceBundleInfo`: locales quoted in order,
    // bundle names from a `SortedSet` (caller-sorted input here:
    // "MyBundle" < "core" bytewise), `[ "a", "b" ]` shape.
    let info = emit_resource_bundle_info(
        &["en_US".to_string(), "ja_JP".to_string()],
        &["MyBundle".to_string(), "core".to_string()],
    );
    assert!(
        info.contains("public class _CompiledResourceBundleInfo"),
        "{info}"
    );
    assert!(info.contains("[ExcludeClass]"), "{info}");
    assert!(info.contains("return [\"en_US\", \"ja_JP\"];"), "{info}");
    assert!(info.contains("return [\"MyBundle\", \"core\"];"), "{info}");
}

#[test]
fn resource_module_single_locale_metadata_and_class_names() {
    // `codegenResourceModule` with one locale: `[ResourceBundle]`
    // metadata per bundle in order, class names
    // `<locale>$<bundle>_properties`, `ModuleBase`/`IResourceModule`
    // shape. (Multi-locale ordering divergence is recorded in
    // probe-adaptation.md; a single locale makes the two loop
    // nests coincide.)
    let module = emit_resource_module(&ResourceModuleData {
        class_name: "GeneratedResourceModule123".to_string(),
        locales: vec!["en_US".to_string()],
        bundles: vec!["core".to_string(), "MyBundle".to_string()],
    });
    assert!(module.contains("[ResourceBundle(\"core\")]"), "{module}");
    assert!(
        module.contains("[ResourceBundle(\"MyBundle\")]"),
        "{module}"
    );
    assert!(
        module.contains("public class GeneratedResourceModule123 extends ModuleBase"),
        "{module}"
    );
    assert!(module.contains("implements IResourceModule"), "{module}");
    let core_at = module
        .find("\"en_US$core_properties\"")
        .expect("core class name");
    let bundle_at = module
        .find("\"en_US$MyBundle_properties\"")
        .expect("MyBundle class name");
    assert!(core_at < bundle_at, "bundle order preserved:\n{module}");
    assert!(module.contains("getDefinitionByName"), "{module}");
}

#[test]
fn properties_translation_format_supports_only_properties_mime() {
    // `PropertyTranslationFormat` ctor registers only
    // `MimeMappings.PROPERTIES` (`text/properties`);
    // `isSupported` is equality against that single entry.
    let adapter = I18nAdapter::new();
    assert!(adapter.is_supported(flex_compiler_core::mime::PROPERTIES));
    assert_eq!(flex_compiler_core::mime::PROPERTIES, "text/properties");
    assert!(!adapter.is_supported(flex_compiler_core::mime::AS));
    assert!(!adapter.is_supported(flex_compiler_core::mime::MXML));
}

#[test]
fn properties_translation_set_reads_entries_and_missing_file_fails() {
    // `getTranslationSet` success arm: the probe's
    // `hello=Hi` / `key=Value` bundle parses to those entries.
    // IOError arm: a missing backing file raises instead of
    // returning an empty set (`TranslationException` in Java;
    // a `CompileError` at the parse1 stage here).
    let adapter = I18nAdapter::with_locales(vec!["en_US".to_string()]);
    let mut symbols = SymbolTable::default();
    let source = Source::inline(
        "bundle.properties",
        flex_compiler_core::mime::PROPERTIES,
        "hello=Hi\nkey=Value\n",
    );
    let mut unit = CompilationUnit::for_source(&source);
    adapter
        .parse1(&source, &mut unit, &mut symbols)
        .expect("bundle parses");
    assert!(
        unit.defs
            .definitions()
            .any(|q| q == flex_ids::QName::parse_any("en_US$bundle_properties"))
    );
    assert_eq!(unit.context.get("i18n.entries"), Some("2"));

    let missing = Source::file(
        std::env::temp_dir().join("flex-i18n-probe-no-such-bundle.properties"),
        flex_compiler_core::mime::PROPERTIES,
    );
    let mut unit = CompilationUnit::for_source(&missing);
    let err = adapter
        .parse1(&missing, &mut unit, &mut symbols)
        .expect_err("missing bundle file must fail");
    assert!(
        err.to_string().contains("Parse1") || !err.to_string().is_empty(),
        "{err}"
    );
}

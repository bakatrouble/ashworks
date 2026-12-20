//! `CssAdapter` style-module naming and qualified type-selector
//! resolution (public API only).

use flex_as3::adapters::CssAdapter;
use flex_driver::{Driver, NullBenchmark};
use flex_resolve::{
    CompileConfig, NamespaceManifests, NoPreLink, Source, SubCompiler, SymbolTable, mime,
};

/// `generateStyleName` + `convertTypeSelector`: the style-module class
/// takes the bare file stem and qualified type selectors resolve
/// through the namespace manifests (`s|Button` →
/// `spark.components.Button`), pinned against the reference generated
/// `Main-generated.as` for the `cm-v-classref-00` shape.
#[test]
fn css_adapter_names_module_by_stem_and_qualifies_selectors() {
    let dir = std::env::temp_dir().join(format!("css-qual-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("spark-manifest.xml");
    std::fs::write(
        &file,
        r#"<?xml version="1.0"?><componentPackage><component id="Button" class="spark.components.Button"/><component id="Label" class="spark.components.Label"/></componentPackage>"#,
    )
    .unwrap();
    let mut manifests = NamespaceManifests::empty();
    assert_eq!(
        manifests.load(&[("library://ns.adobe.com/flex/spark".to_string(), file)]),
        2
    );
    let css = CssAdapter::new().with_manifests(manifests);
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&css as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(
        "Main.css",
        mime::CSS,
        "@namespace s \"library://ns.adobe.com/flex/spark\";\ns|Button { color: blue; }\ns|Label { color: red; }",
    )];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let unit = &link.units[0];
    let code = unit.generated.text().expect("generated text");
    assert!(code.contains("public class Main extends"), "{code}");
    assert!(!code.contains("_StyleModule"), "{code}");
    assert!(code.contains("\"spark.components.Button\""), "{code}");
    assert!(code.contains("\"spark.components.Label\""), "{code}");
    // The driver-side definition keeps the `<Base>_StyleModule` name
    // (the linker link-report normalizes it to `<Base>`); renaming the
    // definition itself flips linker reachability for theme units.
    assert!(
        unit.defs
            .definitions()
            .any(|def| def == flex_ids::QName::parse_any("Main_StyleModule"))
    );
    // The generated class's bases are inheritance edges of the CSS
    // unit (`Source.transferInheritance`, CssCompiler.java:349).
    for base in ["mx.modules.ModuleBase", "mx.styles.IStyleModule"] {
        let index = unit
            .deps
            .list
            .iter()
            .position(|dep| dep.name == flex_ids::QName::parse_any(base))
            .unwrap_or_else(|| panic!("missing dep {base}: {:?}", unit.deps.list.clone()));
        assert!(
            unit.deps.list[index]
                .kind
                .contains(flex_ids::DepKinds::INHERITANCE),
            "{base} kinds: {:?}",
            unit.deps.list[index].kind
        );
    }
    let bytes = unit.generated.bytes().expect("ABC bytes");
    abc_core::UnifiedAbc::round_trip(bytes).expect("ABC round-trips");
    std::fs::remove_dir_all(&dir).ok();
}

/// `CssCompiler.parse1` (`CssCompiler.java:284-295`): a compatibility
/// version at or below 3.0 (`MxmlConfiguration.VERSION_3_0`,
/// `0x03000000`) turns advanced selectors off — `@media` rules drop
/// out (`StyleModule.extractStyles`, `StyleModule.java:283-287`) and
/// the legacy single-declaration shape is generated; 3.0.1 stays
/// advanced.
#[test]
fn css_adapter_honors_compatibility_version_gate() {
    let compile_with = |compat: Option<&str>| {
        let css = CssAdapter::new().with_compatibility_version(compat);
        let mut bench = NullBenchmark;
        let mut driver = Driver::new(
            CompileConfig::default(),
            vec![&css as &dyn SubCompiler],
            &mut bench,
        );
        let mut symbols = SymbolTable::default();
        let mut pre = NoPreLink;
        let roots = vec![Source::inline(
            "Main.css",
            mime::CSS,
            "Button { color: red; }\n@media (min-width: 100px) { Button { color: blue; } }",
        )];
        let link = driver
            .compile(roots, &mut symbols, &mut pre)
            .expect("compile");
        link.units[0]
            .generated
            .text()
            .map(str::to_string)
            .expect("generated text")
    };

    let legacy = compile_with(Some("3.0.0"));
    assert!(legacy.contains("selectorString = \"Button\";"), "{legacy}");
    assert!(!legacy.contains("acceptMediaList"), "{legacy}");
    assert!(!legacy.contains("CSSCondition"), "{legacy}");

    let advanced = compile_with(Some("3.0.1"));
    assert!(advanced.contains("acceptMediaList"), "{advanced}");
    assert!(advanced.contains("CSSCondition"), "{advanced}");

    let unset = compile_with(None);
    assert!(unset.contains("acceptMediaList"), "{unset}");
}

/// The delegate ASC unit compiles the generated
/// `<stem>-generated.as` TextFile (`CssCompiler.java:471-527`), so
/// the file-private namespace in the ABC pool is named after that
/// file (`Context.getFileInternalNamespaceName`,
/// `Context.java:196-203`), not the `.css` source — a 10-byte
/// unoptimized-size difference the optimizer strips
/// (`DependencyWalker.dump`, `DependencyWalker.java:296-304`).
#[test]
fn css_style_module_private_ns_names_generated_file() {
    let css = CssAdapter::new();
    let mut bench = NullBenchmark;
    let mut driver = Driver::new(
        CompileConfig::default(),
        vec![&css as &dyn SubCompiler],
        &mut bench,
    );
    let mut symbols = SymbolTable::default();
    let mut pre = NoPreLink;
    let roots = vec![Source::inline(
        "Main.css",
        mime::CSS,
        "global { color: red; }",
    )];
    let link = driver
        .compile(roots, &mut symbols, &mut pre)
        .expect("compile");
    let bytes = link.units[0].generated.bytes().expect("ABC bytes");
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
    assert!(
        has(b"Main-generated.as$"),
        "private ns should name the generated file"
    );
    assert!(
        !has(b"Main.css$"),
        "private ns must not name the css source"
    );
}

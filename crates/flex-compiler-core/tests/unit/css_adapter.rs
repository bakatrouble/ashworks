//! `CssAdapter` style-module naming and qualified type-selector
//! resolution (public API only).

use flex_compiler_core::{
    CompileConfig, CssAdapter, Driver, NamespaceManifests, NoPreLink, NullBenchmark, Source,
    SubCompiler, SymbolTable, mime,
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
    let code = unit.generated_text.as_ref().expect("generated text");
    assert!(code.contains("public class Main extends"), "{code}");
    assert!(!code.contains("_StyleModule"), "{code}");
    assert!(code.contains("\"spark.components.Button\""), "{code}");
    assert!(code.contains("\"spark.components.Label\""), "{code}");
    // The driver-side definition keeps the `<Base>_StyleModule` name
    // (the linker link-report normalizes it to `<Base>`); renaming the
    // definition itself flips linker reachability for theme units.
    assert!(unit.definitions.contains(&"Main_StyleModule".to_string()));
    let bytes = unit.bytes.as_ref().expect("ABC bytes");
    abc::AbcFile::round_trip(bytes).expect("ABC round-trips");
    std::fs::remove_dir_all(&dir).ok();
}

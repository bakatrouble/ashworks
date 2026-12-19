//! Resolve tests (public API only).
//!
//! Covers source-path lookup, SWC libpath seeding, missing-source
//! discovery, `{locale}` expansion, namespace manifests, and component
//! QName mapping — all through the public entry points.

use flex_ids::{DepKinds, QName};
use std::io::Write;
use std::path::{Path, PathBuf};

use asc_frontend::semantics::DefinitionCatalog as _;
use flex_compiler_core::{
    CompilationUnit, CompilerContext, NamespaceManifests, SourcePath, SwcLibpath, SymbolCatalog,
    SymbolTable, Workflow, component_qname, discover_missing_sources, expand_locale_token,
    expand_path_element, expand_path_list, is_wildcard_spec, mime, package_of_namespace_uri,
};

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn source_path_finds_as_file() {
    let dir = scratch_dir("resolve_as");
    let target = dir.join("com/example/Foo.as");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "package com.example { public class Foo {} }").unwrap();
    let path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let found = path
        .find_file("com.example.Foo")
        .expect("no duplicate")
        .expect("found");
    assert_eq!(found, target);
    let source = path.resolve_source("com.example.Foo").expect("source");
    assert_eq!(source.mime, mime::AS);
    assert_eq!(
        source.load_text().unwrap(),
        "package com.example { public class Foo {} }"
    );
    assert!(path.resolve_source("com.example.Missing").is_none());
    std::fs::remove_dir_all(&dir).ok();
}

/// Proven shape: mirrors `flex_swc::catalog::tests::SAMPLE` (kept local
/// because that constant is `pub(crate)` — thin-boundary note).
const CATALOG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions>
<swc version="1.2" />
<flex version="4.16.1" build="20171115" minimumSupportedVersion="3.0.0" />
  </versions>
  <features>
<feature-script-deps />
<feature-files />
  </features>
  <components>
<component className="mx.controls:Button" name="Button" uri="mx/controls/Button" />
  </components>
  <libraries>
<library path="library.swf">
  <script name="mx/controls/Button" mod="1510700000000" signatureChecksum="42">
    <def id="mx.controls:Button" />
    <dep id="mx.core:UIComponent" type="i" />
    <dep id="flash.events:MouseEvent" type="s" />
  </script>
  <keep-as3-metadata>
    <metadata name="Bindable" />
  </keep-as3-metadata>
  <digests>
    <digest type="SHA-256" signed="false" value="abc123" />
  </digests>
</library>
  </libraries>
  <files>
<file path="docs/readme.txt" mod="1510700000000" />
  </files>
</swc>"#;

fn write_test_swc(dir: &Path) -> PathBuf {
    let path = dir.join("test.swc");
    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("catalog.xml", opts).unwrap();
    zip.write_all(CATALOG.as_bytes()).unwrap();
    zip.finish().unwrap();
    path
}

#[test]
fn swc_libpath_seeds_symbols_and_lookup() {
    let dir = scratch_dir("resolve_swc");
    let swc_path = write_test_swc(&dir);
    let mut libpath = SwcLibpath::default();
    libpath.load_one(&swc_path).expect("load");
    assert_eq!(libpath.swc_count(), 1);
    assert!(libpath.lookup_def("mx.controls:Button").is_some());
    assert!(libpath.lookup_def("mx.controls.Button").is_some());
    assert!(libpath.lookup_def("nope:Missing").is_none());

    let mut symbols = SymbolTable::default();
    let count = libpath.seed_symbols(&mut symbols);
    assert_eq!(count, 1);
    assert_eq!(
        symbols.lookup("mx.controls:Button"),
        Some(swc_path.to_string_lossy().as_ref() as &str)
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// Blank `Main.as` unit with the given dependencies (shared literal).
fn blank_main_unit(dependencies: &[&str]) -> CompilationUnit {
    CompilationUnit {
        source_name: "Main.as".into(),
        resolve_state: flex_compiler_core::UnitResolveState::default(),
        workflow: Workflow::default(),
        context: CompilerContext::default(),
        bytes: None,
        definitions: vec![],
        defined_classes: Vec::new(),
        deps: flex_compiler_core::Deps {
            list: dependencies
                .iter()
                .map(|name| {
                    flex_compiler_core::Dependency::new(QName::parse_any(name), DepKinds::NONE)
                })
                .collect(),
            ..flex_compiler_core::Deps::default()
        },
        class_census: Vec::new(),
        external_classes: std::sync::Arc::default(),
        generated_text: None,
        diags: flex_compiler_core::Diags::default(),
        mixins: Vec::new(),
        extra_classes: Vec::new(),
        resource_bundle_history: Vec::new(),
        licensed_class_reqs: Vec::new(),
        resource_bundles: Vec::new(),
        assets: Vec::new(),
        embeds: Vec::new(),
        embed_classes: Vec::new(),
        mxml_components: Vec::new(),
        mxml_known_defs: Vec::new(),
        parse_probes: Vec::new(),
        file_private_rank: None,
        file_includes: Vec::new(),
        generated_kind: flex_compiler_core::GeneratedKind::None,
    }
}

#[test]
fn discover_missing_sources_skips_satisfied() {
    let dir = scratch_dir("resolve_disc");
    let target = dir.join("com/example/Foo.as");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "package com.example { public class Foo {} }").unwrap();
    let path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let mut symbols = SymbolTable::default();
    symbols.define("flash.display:Sprite", "playerglobal");

    let units = vec![blank_main_unit(&[
        "com.example.Foo",
        "flash.display.Sprite",
        "mx.controls:Button",
    ])];
    // `flash.*` / `mx.*` are external (player / framework): skipped
    // quietly. Only the source-path file is discovered.
    let found = discover_missing_sources(&units, &[], &symbols, Some(&path), None);
    assert_eq!(found.len(), 1);
    assert!(found[0].name.ends_with("Foo.as"), "{}", found[0].name);
    assert_eq!(found[0].mime, mime::AS);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn wildcard_specs_detected() {
    assert!(is_wildcard_spec("mx.controls.*"));
    assert!(is_wildcard_spec("mx.controls:*"));
    assert!(is_wildcard_spec("*"));
    assert!(!is_wildcard_spec("mx.controls.Button"));
    assert!(!is_wildcard_spec("Button"));
}

#[test]
fn symbol_catalog_covers_both_qname_folds() {
    let mut symbols = SymbolTable::default();
    symbols.define("mx.controls:Button", "framework.swc");
    symbols.define("flash.display.Sprite", "playerglobal");
    let catalog = SymbolCatalog::new(&symbols);
    assert!(catalog.has_definition("mx.controls:Button"));
    assert!(catalog.has_definition("mx.controls.Button"));
    assert!(catalog.has_definition("flash.display.Sprite"));
    assert!(!catalog.has_definition("mx.controls.Label"));
    assert!(!catalog.has_definition("no.such.Widget"));
}

#[test]
fn discover_skips_wildcard_specs() {
    // A stale `.*` dep never becomes a source discovery (no file is
    // literally named `*`); only the precise QName pulls.
    let dir = scratch_dir("resolve_wildcard");
    let target = dir.join("com/example/Foo.as");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "package com.example { public class Foo {} }").unwrap();
    let path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let units = vec![blank_main_unit(&["com.example.*", "com.example.Foo"])];
    let found = discover_missing_sources(&units, &[], &SymbolTable::default(), Some(&path), None);
    assert_eq!(found.len(), 1);
    assert!(found[0].name.ends_with("Foo.as"), "{}", found[0].name);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn locale_token_expands_per_java_doc_cases() {
    let one = vec!["en_US".to_string()];
    let two = vec!["en_US".to_string(), "ja_JP".to_string()];
    let none: Vec<String> = vec![];
    // `-source-path=foo,bar/{locale},baz -locale=en_US` → foo,bar/en_US,baz.
    assert_eq!(
        expand_locale_token("bar/{locale}", &one),
        vec!["bar/en_US".to_string()]
    );
    // Two locales splice in place.
    assert_eq!(
        expand_locale_token("bar/{locale}", &two),
        vec!["bar/en_US".to_string(), "bar/ja_JP".to_string()]
    );
    // Empty locales drop the entry.
    assert!(expand_locale_token("bar/{locale}", &none).is_empty());
    // Token-free entries pass through even with no locales.
    assert_eq!(expand_locale_token("foo", &none), vec!["foo".to_string()]);
    // Whole-list order: variants splice where the entry stood.
    assert_eq!(
        expand_path_list(
            &[
                "foo".to_string(),
                "bar/{locale}".to_string(),
                "baz".to_string()
            ],
            "/flex",
            &two,
        ),
        vec![
            "foo".to_string(),
            "bar/en_US".to_string(),
            "bar/ja_JP".to_string(),
            "baz".to_string()
        ]
    );
}

#[test]
fn path_element_expands_flexlib_then_locale() {
    let locales = vec!["en_US".to_string()];
    assert_eq!(
        expand_path_element("${flexlib}/locale/{locale}", "/sdk/frameworks", &locales),
        vec!["/sdk/frameworks/locale/en_US".to_string()]
    );
    // Library-path-only tokens stay verbatim (noted gap).
    assert_eq!(
        expand_path_element("{playerglobalHome}/11.1/playerglobal.swc", "/sdk", &locales),
        vec!["{playerglobalHome}/11.1/playerglobal.swc".to_string()]
    );
}

#[test]
fn package_uri_detection() {
    assert_eq!(
        package_of_namespace_uri("graphics.views.comps.*"),
        Some("graphics.views.comps".to_string())
    );
    assert_eq!(
        package_of_namespace_uri("fxg.views.*"),
        Some("fxg.views".to_string())
    );
    assert_eq!(
        package_of_namespace_uri("library://ns.adobe.com/flex/spark"),
        None
    );
    assert_eq!(
        package_of_namespace_uri("http://ns.adobe.com/mxml/2009"),
        None
    );
    assert_eq!(package_of_namespace_uri("*"), None);
    assert_eq!(package_of_namespace_uri(""), None);
}

#[test]
fn bare_star_namespace_is_the_empty_package() {
    // `NameMappings.java:89-92`: namespace `*` concatenates to the
    // local part alone, so same-package sibling classes resolve by
    // bare name; `pkg.*` prefixes its package as before.
    let manifests = NamespaceManifests::empty();
    assert_eq!(
        component_qname("*", "Base", &manifests),
        Some("Base".to_string())
    );
    assert_eq!(
        component_qname("helpers.*", "Util", &manifests),
        Some("helpers.Util".to_string())
    );
    assert_eq!(
        component_qname("library://ns.adobe.com/flex/spark", "Button", &manifests),
        None
    );
}

const MANIFEST: &str = r#"<?xml version="1.0"?>
<componentPackage>
<component id="Button" class="spark.components.Button"/>
<component class="spark.components.CheckBox" id="CheckBox" />
<component id="NoClass" lookupOnly="true"/>
<component id="Array" class="Array" lookupOnly="true"/>
</componentPackage>"#;

#[test]
fn manifest_maps_id_to_class() {
    let dir = scratch_dir("resolve_manifest");
    let file = dir.join("spark-manifest.xml");
    std::fs::write(&file, MANIFEST).unwrap();
    let mut manifests = NamespaceManifests::empty();
    let loaded = manifests.load(&[("library://spark".to_string(), file)]);
    assert_eq!(loaded, 3, "id-less / class-less entries skipped");
    assert_eq!(
        manifests.lookup("library://spark", "Button"),
        Some("spark.components.Button")
    );
    // Attribute order does not matter.
    assert_eq!(
        manifests.lookup("library://spark", "CheckBox"),
        Some("spark.components.CheckBox")
    );
    assert_eq!(manifests.lookup("library://spark", "Missing"), None);
    // Wrong URI namespace misses even with the right id.
    assert_eq!(manifests.lookup("library://mx", "Button"), None);
    // Missing files are skipped, not fatal.
    let skipped = manifests.load(&[("u".to_string(), dir.join("nope.xml"))]);
    assert_eq!(skipped, 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn component_qname_prefers_package_form_then_manifest() {
    let dir = scratch_dir("resolve_qname_manifest");
    let file = dir.join("spark-manifest.xml");
    std::fs::write(
        &file,
        r#"<?xml version="1.0"?><componentPackage><component id="Button" class="spark.components.Button"/></componentPackage>"#,
    )
    .unwrap();
    let mut manifests = NamespaceManifests::empty();
    assert_eq!(manifests.load(&[("library://spark".to_string(), file)]), 1);
    assert_eq!(
        component_qname("graphics.views.comps.*", "RectBasic3", &manifests),
        Some("graphics.views.comps.RectBasic3".to_string())
    );
    assert_eq!(
        component_qname("library://spark", "Button", &manifests),
        Some("spark.components.Button".to_string())
    );
    assert_eq!(component_qname("library://spark", "Nope", &manifests), None);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn resolve_component_searches_all_source_path_dirs() {
    // Sibling staged beyond the target's own dir (blocker 7): the first
    // directory holds nothing; the package file lives in the second.
    let dir = scratch_dir("resolve_multi");
    let elsewhere = dir.join("elsewhere");
    std::fs::create_dir_all(elsewhere.join("comps")).unwrap();
    std::fs::write(
        elsewhere.join("comps/Widget.as"),
        "package comps { public class Widget {} }",
    )
    .unwrap();
    let path = SourcePath::from_directories(
        vec![
            dir.to_string_lossy().into_owned(),
            elsewhere.to_string_lossy().into_owned(),
        ],
        false,
    );
    let manifests = NamespaceManifests::empty();
    let found = path
        .resolve_component("comps.*", "Widget", &manifests)
        .expect("sibling found in second dir");
    assert!(found.name.ends_with("Widget.as"), "{}", found.name);
    assert!(
        path.resolve_component("comps.*", "Missing", &manifests)
            .is_none()
    );
    std::fs::remove_dir_all(&dir).ok();
}

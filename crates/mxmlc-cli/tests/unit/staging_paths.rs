//! `staging` path/staging tests: source-path dirs, themes, MXML
//! component staging, locale SWCs and properties bundles — all through the
//! public `staging::paths` and `staging::env` functions.

use flex_compiler_core::{NamespaceManifests, SourcePath};
use mxmlc_cli::staging::env::{self, PropertiesBundleProvider};
use mxmlc_cli::staging::{locale, paths};

const MINI_CATALOG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions><swc version="1.2" /></versions>
  <libraries>
    <library path="library.swf">
      <script name="rb/Core" mod="1" signatureChecksum="2">
        <def id="rb:Core" />
      </script>
    </library>
  </libraries>
</swc>"#;

fn write_swc(dir: &std::path::Path, name: &str) {
    use std::io::Write as _;
    let path = dir.join(name);
    let file = std::fs::File::create(&path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("catalog.xml", opts).unwrap();
    zip.write_all(MINI_CATALOG.as_bytes()).unwrap();
    zip.finish().unwrap();
}

#[test]
fn source_path_dirs_target_parent_first() {
    let locales = vec!["en_US".to_string()];
    let dirs = paths::source_path_dirs(
        "views",
        &["cli-dir".to_string(), "a,b".to_string()],
        &["locale/{locale}".to_string()],
        "/flexlib-that-does-not-exist",
        &locales,
    );
    assert_eq!(dirs[0], "views");
    assert!(dirs.contains(&"cli-dir".to_string()));
    assert!(dirs.contains(&"a".to_string()));
    assert!(dirs.contains(&"b".to_string()));
    // `{locale}` expanded in place (flexlib missing → verbatim).
    assert!(dirs.contains(&"locale/en_US".to_string()));
}

#[test]
fn themes_cli_wins_over_config() {
    let dir = std::env::temp_dir().join(format!("staging_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let css = dir.join("a.css");
    std::fs::write(&css, "s|Button { color: red; }").unwrap();
    let (found, missing) = paths::resolve_themes(
        &[css.to_string_lossy().into_owned()],
        &["themes/Spark/spark.css".to_string()],
        "/flexlib-that-does-not-exist",
    );
    assert_eq!(found, vec![css]);
    assert!(missing.is_empty());
    // Missing files are reported, never silently staged.
    let (found, missing) = paths::resolve_themes(
        &[],
        &["nope.css".to_string()],
        "/flexlib-that-does-not-exist",
    );
    assert!(found.is_empty());
    assert_eq!(missing, vec!["nope.css"]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mxml_staging_pulls_package_sibling() {
    let dir = std::env::temp_dir().join(format!("staging_mxml_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("comps")).unwrap();
    std::fs::write(
        dir.join("comps/Widget.as"),
        "package comps { public class Widget {} }",
    )
    .unwrap();
    let path = SourcePath {
        directories: vec![dir.to_string_lossy().into_owned()],
        allow_overlap: false,
    };
    let text = "<s:Group xmlns:s=\"library://ns.adobe.com/flex/spark\" \
            xmlns:comps=\"comps.*\"><comps:Widget/><comps:Missing/></s:Group>";
    let staged = paths::stage_mxml_components(text, &path, &NamespaceManifests::empty());
    assert_eq!(staged.len(), 1, "{staged:?}");
    assert!(staged[0].name.ends_with("Widget.as"), "{}", staged[0].name);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mxml_staging_uses_manifest_mapping() {
    let dir = std::env::temp_dir().join(format!("staging_mani_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("spark/components")).unwrap();
    std::fs::write(
        dir.join("spark/components/Button.as"),
        "package spark.components { public class Button {} }",
    )
    .unwrap();
    std::fs::write(
            dir.join("custom-manifest.xml"),
            "<componentPackage><component id=\"Button\" class=\"spark.components.Button\"/></componentPackage>",
        )
        .unwrap();
    let path = SourcePath {
        directories: vec![dir.to_string_lossy().into_owned()],
        allow_overlap: false,
    };
    let mut manifests = NamespaceManifests::empty();
    manifests.load(&[(
        "library://custom".to_string(),
        dir.join("custom-manifest.xml"),
    )]);
    let text = "<s:Group xmlns:c=\"library://custom\"><c:Button/></s:Group>";
    let staged = paths::stage_mxml_components(text, &path, &manifests);
    assert_eq!(staged.len(), 1, "{staged:?}");
    assert!(staged[0].name.ends_with("Button.as"), "{}", staged[0].name);
    // Framework URIs are never staged from source.
    let fw = "<s:Group xmlns:s=\"library://ns.adobe.com/flex/spark\"><s:Button/></s:Group>";
    assert!(paths::stage_mxml_components(fw, &path, &manifests).is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn locale_swc_loading_seeds_bundles() {
    let flexlib = std::env::temp_dir().join(format!("staging_loc_{}", std::process::id()));
    let en_us = flexlib.join("locale").join("en_US");
    std::fs::create_dir_all(&en_us).unwrap();
    write_swc(&en_us, "core_rb.swc");
    let mut libpath = flex_compiler_core::SwcLibpath::default();
    let loaded = locale::load_locale_swcs(
        &mut libpath,
        &flexlib.to_string_lossy(),
        &["en_US".to_string()],
    );
    assert_eq!(loaded, 1);
    assert!(libpath.lookup_def("rb:Core").is_some());
    // Missing locale dirs are skipped, not fatal.
    let skipped = locale::load_locale_swcs(
        &mut libpath,
        &flexlib.to_string_lossy(),
        &["xx_YY".to_string()],
    );
    assert_eq!(skipped, 0);
    std::fs::remove_dir_all(&flexlib).ok();
}

#[test]
fn locale_library_path_entries_expand_and_load() {
    let flexlib = std::env::temp_dir().join(format!("staging_lib_{}", std::process::id()));
    let en_us = flexlib.join("locale").join("en_US");
    std::fs::create_dir_all(&en_us).unwrap();
    write_swc(&en_us, "core_rb.swc");
    let mut libpath = flex_compiler_core::SwcLibpath::default();
    let loaded = paths::load_locale_library_entries(
        &mut libpath,
        &["locale/{locale}".to_string(), "libs".to_string()],
        &flexlib.to_string_lossy(),
        &["en_US".to_string()],
    );
    // Only `{locale}`-carrying entries load here (`libs` is covered by
    // the whole-tree scan, never by this path).
    assert_eq!(loaded, 1);
    assert!(libpath.lookup_def("rb:Core").is_some());
    std::fs::remove_dir_all(&flexlib).ok();
}

#[test]
fn flat_swc_dir_scan_counts_only_swc() {
    let dir = std::env::temp_dir().join(format!("staging_flat_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    write_swc(&dir, "a.swc");
    std::fs::write(dir.join("note.txt"), "not a swc").unwrap();
    let mut libpath = flex_compiler_core::SwcLibpath::default();
    assert_eq!(paths::load_swc_dir_flat(&mut libpath, &dir), 1);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn properties_bundles_stage_locale_dirs_only() {
    let dir = std::env::temp_dir().join(format!("staging_props_{}", std::process::id()));
    let en = dir.join("locale").join("en_US");
    std::fs::create_dir_all(&en).unwrap();
    std::fs::write(en.join("core.properties"), "title=Hello\\u0020World\n").unwrap();
    std::fs::write(en.join("note.txt"), "not a bundle").unwrap();
    let staged = env::stage_properties_bundles(
        &dir.to_string_lossy(),
        &["en_US".to_string(), "xx".to_string()],
    );
    assert_eq!(staged.len(), 1);
    let pairs = env::parse_properties_file("title=Hello\\u0020World\n");
    assert_eq!(
        pairs,
        vec![("title".to_string(), "Hello World".to_string())]
    );
    assert!(
        mxmlc_cli::staging::env::NoPropertiesBundles
            .bundle_for("a", "b", "en_US")
            .is_none()
    );
    std::fs::remove_dir_all(&dir).ok();
}

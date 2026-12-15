//! Java probe adaptations for the resid slice: `ResourceBundlePath`
//! ctor/getters/flat-name lookup (`ResourceBundlePath.java:41-58,
//! 169-177,179-207`), the `SourceList.findSource` hit/miss shape
//! (`SourceList.java:195-240`), and `MimeMappings` extension
//! classification (`MimeMappings.java:53-77,197-220`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use flex_compiler_core::{ResourceBundlePath, Source, SourceList, SourceResolver, mime};

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_resid_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn s(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Java ctor (`ResourceBundlePath.java:41-58`): the application
/// parent leads each locale's directory list when it is an existing
/// directory outside every classpath entry
/// (`addApplicationParentToSourcePath`, `SourcePath.java:277-288`),
/// then only existing classpath directories follow
/// (`addPathElements` `:290-323`).
#[test]
fn resource_bundle_from_classpaths_prepends_app_parent() {
    let dir = scratch_dir("rbpaths");
    let app_parent = dir.join("app");
    let classpath = dir.join("classpath");
    let sub = classpath.join("sub");
    std::fs::create_dir_all(&app_parent).unwrap();
    std::fs::create_dir_all(&sub).unwrap();
    let missing = dir.join("missing");
    let a_file = dir.join("plain.txt");
    std::fs::write(&a_file, "x").unwrap();

    let mut per_locale: HashMap<String, Vec<String>> = HashMap::new();
    per_locale.insert(
        "en_US".to_string(),
        vec![s(&classpath), s(&missing), s(&a_file)],
    );
    let rb = ResourceBundlePath::from_classpaths(
        vec!["en_US".to_string()],
        &per_locale,
        Some(&s(&app_parent)),
    );
    // `getLocales()` / `getResourceBundlePaths()` (`:169-177`).
    assert_eq!(rb.locales(), ["en_US"]);
    assert_eq!(
        rb.resource_bundle_paths()["en_US"],
        vec![s(&app_parent), s(&classpath)],
        "app parent first; missing dirs and files dropped"
    );

    // An app parent already inside a classpath entry is not
    // prepended again (one-way subdirectory check).
    let nested = ResourceBundlePath::from_classpaths(
        vec!["en_US".to_string()],
        &per_locale,
        Some(&s(&sub)),
    );
    assert_eq!(
        nested.resource_bundle_paths()["en_US"],
        vec![s(&classpath)],
        "subdirectory app parent stays out"
    );

    // A nonexistent app parent is never added.
    let absent = ResourceBundlePath::from_classpaths(
        vec!["en_US".to_string()],
        &per_locale,
        Some(&s(&missing)),
    );
    assert_eq!(absent.resource_bundle_paths()["en_US"], vec![s(&classpath)]);

    std::fs::remove_dir_all(&dir).ok();
}

/// Java `findVirtualFiles(rbName)` (`:179-207`) with a flat bundle
/// name: the per-locale `.properties` file under that name wins;
/// an absent name leaves the locale slot empty.
#[test]
fn resource_bundle_flat_name_finds_properties_file() {
    let dir = scratch_dir("rbflat");
    let en = dir.join("en_US");
    std::fs::create_dir_all(&en).unwrap();
    std::fs::write(en.join("messages.properties"), "a=b").unwrap();
    let mut rb_directories: HashMap<String, Vec<String>> = HashMap::new();
    rb_directories.insert("en_US".to_string(), vec![s(&en)]);
    let rb = ResourceBundlePath::new(vec!["en_US".to_string()], rb_directories);

    let files = rb.find_virtual_files("messages");
    assert_eq!(files, vec![Some(en.join("messages.properties"))]);
    assert_eq!(rb.find_virtual_files("absent"), vec![None]);
    std::fs::remove_dir_all(&dir).ok();
}

/// Java `SourceList.findSource(namespaceURI, localPart)` (:195-240)
/// resolves the QName the file list was keyed by
/// (`CompilerAPI.constructClassName`) and misses unknown QNames.
/// The Rust `SourceResolver` face resolves the same dotted QName
/// against the listed sources.
#[test]
fn source_list_resolver_hit_and_miss() {
    let dir = scratch_dir("srclist");
    let file = dir.join("p/q/Foo.as");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "package p.q { public class Foo {} }").unwrap();
    let list = SourceList {
        sources: vec![Source::file(&file, mime::AS)],
    };
    let hit = list.resolve("p.q.Foo").expect("p.q.Foo resolves");
    assert_eq!(hit.name, s(&file));
    assert_eq!(hit.mime, mime::AS);
    // Slash form names the same entry (`resolve` normalizes `/`).
    assert!(list.resolve("p/q/Foo").is_some());
    assert!(list.resolve("x.y.Missing").is_none());
    std::fs::remove_dir_all(&dir).ok();
}

/// Java `MimeMappings.findMimeType` (:197-220) matches the file
/// extension case-insensitively (`regionMatches(true, …)`); the
/// default table (:53-77) maps `.as` to `text/as` and leaves
/// `.txt` unmapped — the `FileSpec`/`SourceList` supported-file
/// gate the probe drives with `MimeMappings.AS`.
#[test]
fn mime_for_path_matches_mime_mappings_defaults() {
    use flex_compiler_core::mime_for_path;
    assert_eq!(mime_for_path(Path::new("Foo.as")), Some(mime::AS));
    assert_eq!(mime_for_path(Path::new("Foo.AS")), Some(mime::AS));
    assert_eq!(mime_for_path(Path::new("App.mxml")), Some(mime::MXML));
    assert_eq!(mime_for_path(Path::new("notes.txt")), None);
    assert_eq!(mime_for_path(Path::new("noext")), None);
}

//! SourcePath search fidelity (`SourcePath.java` / `SourcePathBase`):
//! mimeTypes-driven extension search, the more-than-one-component
//! error, the NO_DIR/`misses` caches, filesystem `hasPackage`/
//! `hasDefinition`, the `ResourceBundlePath` locale search, and the
//! `FileUtil.isSubdirectoryOf` index contract.

use std::path::{Path, PathBuf};

use flex_resolve::resolve::{
    ResourceBundlePath, is_subdirectory_of_index, is_subdirectory_of_str_index,
};
use flex_resolve::{SourcePath, mime};

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Java `SourcePathBase.findFile(File, String, String[])` (`:444-464`):
/// the first mime-type hit is kept, a second hit in the same directory
/// throws `MoreThanOneComponentOfTheSameName` instead of returning the
/// first match. Mime order is `WebTierAPI.getSourcePathMimeTypes`
/// (`{AS, MXML, FXG}`, `WebTierAPI.java:346-349`).
#[test]
fn source_path_more_than_one_component_errors() {
    let dir = scratch_dir("resolve_pref");
    std::fs::create_dir_all(&dir).ok();
    std::fs::write(dir.join("App.as"), "class App {}").unwrap();
    std::fs::write(dir.join("App.mxml"), "<App/>").unwrap();
    let path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    let err = path
        .find_file("App")
        .expect_err("duplicate components error");
    assert!(err.file1.ends_with("App.as"), "file1={}", err.file1);
    assert!(err.file2.ends_with("App.mxml"), "file2={}", err.file2);
    // `resolve_source` mirrors the caught `findSource` sites: the error
    // surfaces as a miss, never as the first-match file.
    assert!(path.resolve_source("App").is_none());
    std::fs::remove_dir_all(&dir).ok();
}

/// The extension search is driven by the instance `mimeTypes`
/// (`SourcePathBase.findFile` mime loop `:448`), not a hardcoded list:
/// an FXG-only path finds `.fxg` and ignores `.as`; reversing the order
/// reverses which file the error names first.
#[test]
fn source_path_mime_types_drive_search() {
    let dir = scratch_dir("resolve_mimes");
    std::fs::create_dir_all(&dir).ok();
    std::fs::write(dir.join("App.as"), "class App {}").unwrap();
    std::fs::write(dir.join("App.fxg"), "<Graphic/>").unwrap();
    let fxg_only = SourcePath::from_parts(
        vec![dir.to_string_lossy().into_owned()],
        false,
        vec![mime::FXG.to_string()],
    );
    let found = fxg_only
        .find_file("App")
        .expect("no duplicate")
        .expect("fxg found");
    assert_eq!(found.extension().and_then(|e| e.to_str()), Some("fxg"));
    let reversed = SourcePath::from_parts(
        vec![dir.to_string_lossy().into_owned()],
        false,
        vec![mime::FXG.to_string(), mime::AS.to_string()],
    );
    let err = reversed.find_file("App").expect_err("duplicate");
    assert!(err.file1.ends_with("App.fxg"), "file1={}", err.file1);
    assert!(err.file2.ends_with("App.as"), "file2={}", err.file2);
    std::fs::remove_dir_all(&dir).ok();
}

/// Java `SourcePath.hasPackage` (`SourcePath.java:165-177`) asks the
/// filesystem for the package directory (`hasDirectory` `:216-235`):
/// the empty package always counts, a file never does.
#[test]
fn source_path_has_package_checks_directories() {
    let dir = scratch_dir("resolve_pkg");
    std::fs::create_dir_all(dir.join("com/example")).unwrap();
    std::fs::write(dir.join("com/Leaf.as"), "class Leaf {}").unwrap();
    let path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    assert!(path.has_package(""));
    assert!(path.has_package("com"));
    assert!(path.has_package("com.example"));
    assert!(!path.has_package("com.missing"));
    assert!(!path.has_package("com.Leaf"));
    std::fs::remove_dir_all(&dir).ok();
}

/// The `dirs` NO_DIR cache (`SourcePathBase.findFile` `:474-477,487-491`):
/// a parent directory probed missing stays missing until `clearCache`
/// (`:570-575`), even when the file appears in between.
#[test]
fn source_path_no_dir_cache_holds_until_clear() {
    let dir = scratch_dir("resolve_nodir");
    let path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    assert!(
        path.find_file("com.example.Foo")
            .expect("no duplicate")
            .is_none()
    );
    let target = dir.join("com/example/Foo.as");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "package com.example { public class Foo {} }").unwrap();
    assert!(
        path.find_file("com.example.Foo")
            .expect("no duplicate")
            .is_none(),
        "NO_DIR cache still reports the missed parent"
    );
    path.clear_cache();
    assert_eq!(
        path.find_file("com.example.Foo")
            .expect("no duplicate")
            .expect("found after clear"),
        target
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// The `misses` cache (`SourcePathBase.findSource` `:375-378,414-417`):
/// a class probed missing stays missing through `resolve_source` until
/// `clearCache`.
#[test]
fn source_path_misses_cache_holds_until_clear() {
    let dir = scratch_dir("resolve_misscache");
    std::fs::create_dir_all(&dir).ok();
    let path = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    assert!(path.resolve_source("com.example.Foo").is_none());
    let target = dir.join("com/example/Foo.as");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "package com.example { public class Foo {} }").unwrap();
    assert!(path.resolve_source("com.example.Foo").is_none());
    path.clear_cache();
    assert!(path.resolve_source("com.example.Foo").is_some());
    std::fs::remove_dir_all(&dir).ok();
}

/// Java `SourcePath.hasDefinition` (`:179-214`) catches the
/// more-than-one error per directory and keeps scanning the remaining
/// directories; a total miss lands in `misses`.
#[test]
fn source_path_has_definition_catches_duplicate_per_dir() {
    let dir = scratch_dir("resolve_hasdef");
    let second = dir.join("second");
    std::fs::create_dir_all(&second).unwrap();
    std::fs::write(dir.join("App.as"), "class App {}").unwrap();
    std::fs::write(dir.join("App.mxml"), "<App/>").unwrap();
    std::fs::write(second.join("App.as"), "class App {}").unwrap();
    let path = SourcePath::from_directories(
        vec![
            dir.to_string_lossy().into_owned(),
            second.to_string_lossy().into_owned(),
        ],
        false,
    );
    assert!(path.has_definition("App"), "second dir hit wins");
    let only_dup = SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false);
    assert!(!only_dup.has_definition("App"));
    std::fs::remove_file(dir.join("App.mxml")).unwrap();
    assert!(
        !only_dup.has_definition("App"),
        "misses cache still holds the class"
    );
    only_dup.clear_cache();
    assert!(only_dup.has_definition("App"));
    std::fs::remove_dir_all(&dir).ok();
}

/// Java `ResourceBundlePath.findFile` (`ResourceBundlePath.java:126-167`):
/// per locale (in order) the first directory holding the bundle wins;
/// `name`/`pathRoot` come from the first locale hit; missing locales
/// leave `None` slots.
/// Java `findVirtualFiles` (`:179-207`) swallows the more-than-one
/// error per directory and keeps scanning.
#[test]
fn resource_bundle_path_searches_per_locale() {
    let dir = scratch_dir("resolve_rb");
    let en = dir.join("en_US");
    let ja = dir.join("ja_JP");
    std::fs::create_dir_all(en.join("bundles")).unwrap();
    std::fs::create_dir_all(ja.join("bundles")).unwrap();
    std::fs::write(en.join("bundles/myBundle.properties"), "k=en").unwrap();
    std::fs::write(ja.join("bundles/myBundle.properties"), "k=ja").unwrap();
    std::fs::write(en.join("bundles/only.properties"), "k=en").unwrap();
    let mut rb_directories: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    rb_directories.insert("en_US".to_string(), vec![en.to_string_lossy().into_owned()]);
    rb_directories.insert("ja_JP".to_string(), vec![ja.to_string_lossy().into_owned()]);
    let rb = ResourceBundlePath::new(
        vec!["en_US".to_string(), "ja_JP".to_string()],
        rb_directories,
    );
    let hit = rb
        .find_file("bundles.myBundle")
        .expect("no duplicate")
        .expect("hit");
    assert_eq!(hit.files.len(), 2);
    assert_eq!(
        hit.files[0].as_deref(),
        Some(en.join("bundles/myBundle.properties").as_path())
    );
    assert_eq!(
        hit.files[1].as_deref(),
        Some(ja.join("bundles/myBundle.properties").as_path())
    );
    assert_eq!(hit.path_root.as_deref(), Some(en.as_path()));
    assert!(hit.name.is_some_and(|n| n.ends_with("myBundle.properties")));
    let only = rb
        .find_file("bundles.only")
        .expect("no duplicate")
        .expect("hit");
    assert!(only.files[0].is_some());
    assert!(only.files[1].is_none());
    assert!(
        rb.find_file("bundles.missing")
            .expect("no duplicate")
            .is_none()
    );

    // Duplicate component in en_US (.properties + .xml under two mime
    // types): findFile propagates, findVirtualFiles swallows per-dir.
    std::fs::write(en.join("bundles/myBundle.xml"), "<x/>").unwrap();
    let rb2 = ResourceBundlePath::new(vec!["en_US".to_string(), "ja_JP".to_string()], {
        let mut m: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        m.insert("en_US".to_string(), vec![en.to_string_lossy().into_owned()]);
        m.insert("ja_JP".to_string(), vec![ja.to_string_lossy().into_owned()]);
        m
    })
    .with_mime_types(vec![mime::PROPERTIES.to_string(), "text/xml".to_string()]);
    assert!(rb2.find_file("bundles.myBundle").is_err());
    let files = rb2.find_virtual_files("bundles.myBundle");
    assert!(files[0].is_none(), "en_US duplicate swallowed");
    assert!(files[1].is_some(), "ja_JP still resolves");
    std::fs::remove_dir_all(&dir).ok();
}

/// Java `FileUtil.isSubdirectoryOf(File, List)` (`FileUtil.java:521-536`)
/// returns the first matching index or -1, symmetric in direction;
/// the `(String, VirtualFile[])` overload (`:544-558`) is one-way.
#[test]
fn subdirectory_index_matches_fileutil() {
    let dir = scratch_dir("resolve_subdir");
    let src = dir.join("src");
    let sub = src.join("sub");
    let sib = dir.join("sib");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&sib).unwrap();
    let s = |p: &Path| p.to_string_lossy().into_owned();
    assert_eq!(
        is_subdirectory_of_index(&s(&sub), &[s(&src)]),
        Some(0),
        "subdirectory of the only entry"
    );
    assert_eq!(
        is_subdirectory_of_index(&s(&src), &[s(&sub)]),
        Some(0),
        "vice-versa direction (Java :529-530)"
    );
    assert_eq!(
        is_subdirectory_of_index(&s(&sub), &[s(&sib), s(&src)]),
        Some(1),
        "first matching index wins"
    );
    assert_eq!(is_subdirectory_of_index(&s(&sib), &[s(&src)]), None);
    assert_eq!(
        is_subdirectory_of_index(&s(&src), &[s(&src)]),
        None,
        "equal paths never match (length guard)"
    );
    assert_eq!(is_subdirectory_of_str_index(&s(&sub), &[s(&src)]), Some(0));
    assert_eq!(
        is_subdirectory_of_str_index(&s(&src), &[s(&sub)]),
        None,
        "string overload is one-way (Java :552)"
    );
    std::fs::remove_dir_all(&dir).ok();
}

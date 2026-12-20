//! `SourcePath` resolution edges (`SourcePath.java` /
//! `SourcePathBase`): leading-slash `resolve`, first-directory-wins
//! nested package lookup in dotted and colon forms, the
//! MIME-type→extension table (`MimeMappings.getExtension`), the
//! extension-as-mime-type miss, bundle-path construction
//! (`ResourceBundlePath.from_classpaths`), and the
//! `FileUtil.isSubdirectoryOf` file-path form.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use flex_resolve::resolve::{ResourceBundlePath, is_subdirectory_of_index, mime_extension};
use flex_resolve::{SourcePath, mime};

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("flex_core_spres_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// Java `SourcePath.resolve(String)` (`SourcePath.java:246-264`): a
/// leading-slash path is searched under each source-path directory
/// in order, first existing file wins; anything else (no leading
/// slash, missing file) resolves to null.
#[test]
fn resolve_path_leading_slash_searches_directories_in_order() {
    let dir = scratch_dir("resolve");
    let second = dir.join("second");
    std::fs::create_dir_all(dir.join("p/q")).unwrap();
    std::fs::create_dir_all(second.join("p/q")).unwrap();
    std::fs::write(
        dir.join("p/q/Def.as"),
        "package p.q { public class Def {} }",
    )
    .unwrap();
    std::fs::write(
        second.join("p/q/Only.as"),
        "package p.q { public class Only {} }",
    )
    .unwrap();
    let path = SourcePath::from_directories(
        vec![
            dir.to_string_lossy().into_owned(),
            second.to_string_lossy().into_owned(),
        ],
        false,
    );
    assert_eq!(
        path.resolve_path("/p/q/Def.as"),
        Some(dir.join("p/q/Def.as")),
        "first directory holding the file wins"
    );
    assert_eq!(
        path.resolve_path("/p/q/Only.as"),
        Some(second.join("p/q/Only.as")),
        "second directory is searched when the first misses"
    );
    assert_eq!(
        path.resolve_path("p/q/Def.as"),
        None,
        "no leading slash: not ours"
    );
    assert_eq!(path.resolve_path("/p/q/Missing.as"), None);
    std::fs::remove_dir_all(&dir).ok();
}

/// Java `SourcePath.findFile(String, …)` (`SourcePath.java:146-163`)
/// walks directories in order and the first hit wins; the class name
/// accepts both dotted (`p.q.Def`) and colon (`p.q:Def`) forms
/// (`CompilerAPI.constructClassName` keys; `qname_to_relpath`).
#[test]
fn nested_package_first_directory_wins_in_both_name_forms() {
    let dir = scratch_dir("nested");
    let second = dir.join("second");
    std::fs::create_dir_all(dir.join("p/q")).unwrap();
    std::fs::create_dir_all(second.join("p/q")).unwrap();
    std::fs::write(
        dir.join("p/q/Def.as"),
        "package p.q { public class Def {} }",
    )
    .unwrap();
    std::fs::write(
        second.join("p/q/Def.as"),
        "package p.q { public class Def {} }",
    )
    .unwrap();
    std::fs::write(
        second.join("p/q/Other.as"),
        "package p.q { public class Other {} }",
    )
    .unwrap();
    let path = SourcePath::from_directories(
        vec![
            dir.to_string_lossy().into_owned(),
            second.to_string_lossy().into_owned(),
        ],
        false,
    );
    assert_eq!(
        path.find_file("p.q.Def")
            .expect("no duplicate")
            .expect("hit"),
        dir.join("p/q/Def.as")
    );
    assert_eq!(
        path.find_file("p.q:Def")
            .expect("no duplicate")
            .expect("hit"),
        dir.join("p/q/Def.as"),
        "colon form resolves the same file"
    );
    assert!(path.has_definition("p.q.Other"));
    assert!(!path.has_definition("p.q.Missing"));
    let other = path.resolve_source("p.q.Other").expect("other resolves");
    assert_eq!(
        other.file_path.as_deref(),
        Some(second.join("p/q/Other.as").as_path())
    );
    assert_eq!(other.mime, mime::AS);
    std::fs::remove_dir_all(&dir).ok();
}

/// `MimeMappings.getExtension` (`MimeMappings.java:237-253`) returns
/// the first registered extension per MIME type, or null for
/// unmapped types. `SourcePath` is constructed with MIME types, not
/// extensions: passing `"as"` as a mime type maps to null, which
/// Java concatenates into the candidate name (`"Defnull"`) — a
/// guaranteed miss even when `Def.as` sits in the directory.
#[test]
fn mime_extension_table_and_extension_as_mime_miss() {
    assert_eq!(mime_extension(mime::AS), Some(".as"));
    assert_eq!(mime_extension(mime::MXML), Some(".mxml"));
    assert_eq!(mime_extension(mime::ABC), Some(".abc"));
    assert_eq!(mime_extension("image/jpeg"), Some(".jpg"));
    assert_eq!(mime_extension("as"), None);
    assert_eq!(mime_extension("text/plain"), None);

    let dir = scratch_dir("extmime");
    std::fs::write(dir.join("Def.as"), "package { public class Def {} }").unwrap();
    let wrong = SourcePath::new(vec!["as".to_string()], false);
    let mut wrong = wrong;
    wrong.add_directories(vec![dir.to_string_lossy().into_owned()]);
    assert!(
        wrong.find_file("Def").expect("no duplicate").is_none(),
        "extension-as-mime-type searches for Defnull and misses"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// `SourcePath.addPathElements` appends directories in order
/// (`SourcePath.java:61-64`); the port's `add_directories` keeps
/// that order for the later first-hit-wins search.
#[test]
fn add_directories_appends_in_search_order() {
    let mut path = SourcePath::default();
    path.add_directories(vec!["one".into(), "two".into()]);
    path.add_directories(vec!["three".into()]);
    assert_eq!(path.directories, vec!["one", "two", "three"]);
}

/// `ResourceBundlePath` construction (`ResourceBundlePath.java:41-58`
/// over `SourcePath.addApplicationParentToSourcePath:277-288` and
/// `addPathElements:290-323`): the application parent directory
/// leads each locale list when it is a directory outside every
/// classpath entry; entries that are not directories are dropped.
#[test]
fn bundle_classpaths_prepends_app_parent_and_filters_dirs() {
    let dir = scratch_dir("bundlecp");
    let app = dir.join("app");
    let cp = dir.join("cp");
    let inside = cp.join("sub");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&inside).unwrap();
    let s = |p: &Path| p.to_string_lossy().into_owned();

    let mut per_locale: HashMap<String, Vec<String>> = HashMap::new();
    per_locale.insert("en_US".to_string(), vec![s(&cp), s(&dir.join("missing"))]);
    let rb =
        ResourceBundlePath::from_classpaths(vec!["en_US".to_string()], &per_locale, Some(&s(&app)));
    assert_eq!(
        rb.resource_bundle_paths()["en_US"],
        vec![s(&app), s(&cp)],
        "app parent first, missing entry filtered"
    );

    // App parent inside a classpath entry: not prepended.
    let rb_inside = ResourceBundlePath::from_classpaths(
        vec!["en_US".to_string()],
        &per_locale,
        Some(&s(&inside)),
    );
    assert_eq!(rb_inside.resource_bundle_paths()["en_US"], vec![s(&cp)]);

    // App parent that is not a directory: not prepended.
    let rb_file = ResourceBundlePath::from_classpaths(
        vec!["en_US".to_string()],
        &per_locale,
        Some(&s(&dir.join("nope"))),
    );
    assert_eq!(rb_file.resource_bundle_paths()["en_US"], vec![s(&cp)]);
    std::fs::remove_dir_all(&dir).ok();
}

/// `ResourceBundlePath.findFile` names the result from the first
/// locale that hits (`:152-158`): when the first locale misses, the
/// second locale's file and directory name the hit, and the first
/// slot stays empty.
#[test]
fn bundle_hit_names_first_hit_when_first_locale_misses() {
    let dir = scratch_dir("bundlefirst");
    let fr = dir.join("fr_FR");
    let en = dir.join("en_US");
    std::fs::create_dir_all(&fr).unwrap();
    std::fs::create_dir_all(en.join("bundles")).unwrap();
    std::fs::write(en.join("bundles/only.properties"), "k=en").unwrap();
    let mut dirs: HashMap<String, Vec<String>> = HashMap::new();
    dirs.insert("fr_FR".to_string(), vec![fr.to_string_lossy().into_owned()]);
    dirs.insert("en_US".to_string(), vec![en.to_string_lossy().into_owned()]);
    let rb = ResourceBundlePath::new(vec!["fr_FR".to_string(), "en_US".to_string()], dirs);
    let hit = rb
        .find_file("bundles.only")
        .expect("no duplicate")
        .expect("hit");
    assert_eq!(hit.files[0], None, "fr_FR slot stays empty");
    assert_eq!(
        hit.files[1].as_deref(),
        Some(en.join("bundles/only.properties").as_path())
    );
    assert_eq!(hit.path_root.as_deref(), Some(en.as_path()));
    assert!(
        hit.name
            .as_deref()
            .is_some_and(|n| n.ends_with("only.properties")),
        "name comes from the en_US hit: {hit:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// `FileUtil.isSubdirectoryOf(File, List)` (`FileUtil.java:521-536`)
/// with a *file* path: the file's own string is compared against
/// each canonical directory (`:523-530` — plain `startsWith`, no
/// separator-boundary check), so a sibling tree whose name merely
/// extends the directory name (`src` vs `src2`) matches too.
#[test]
fn subdirectory_of_file_path_and_prefix_sibling() {
    let dir = scratch_dir("subdirfile");
    let src = dir.join("src");
    let src2 = dir.join("src2");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::create_dir_all(&src2).unwrap();
    let canon = |p: &Path| {
        std::fs::canonicalize(p)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    let file = src.join("Main.as");
    std::fs::write(&file, "class Main {}").unwrap();
    assert_eq!(
        is_subdirectory_of_index(&canon(&file), &[canon(&src)]),
        Some(0),
        "a file under the directory matches"
    );
    // Java startsWith has no boundary check: src2/file under src.
    let other = src2.join("Main.as");
    std::fs::write(&other, "class Main {}").unwrap();
    assert_eq!(
        is_subdirectory_of_index(&canon(&other), &[canon(&src)]),
        Some(0),
        "prefix sibling matches the plain startsWith test (FileUtil.java:529)"
    );
    std::fs::remove_dir_all(&dir).ok();
}

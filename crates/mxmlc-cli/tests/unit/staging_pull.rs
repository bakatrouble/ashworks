//! Source-path sibling pull (public staging API only).
//!
//! The reference compiles `helpers/Util.as` for `helpers.Util.run(…)`
//! even though only the target was named, and `nsA.as` for
//! `use namespace nsA`. Staging pre-pulls every source-path hit to a
//! fixpoint so `Analyze1` sees staged siblings instead of failing.

use flex_compiler_core::{Source, SourcePath};
use mxmlc_cli::staging::pull::stage_sibling_sources;

fn scratch_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mxmlc_pull_{}_{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn source_path(dir: &std::path::Path) -> SourcePath {
    SourcePath::from_directories(vec![dir.to_string_lossy().into_owned()], false)
}

fn root(dir: &std::path::Path, name: &str) -> Source {
    Source::file(dir.join(name), flex_compiler_core::mime::AS)
}

fn pulled_names(pulled: &[Source]) -> Vec<String> {
    let mut names: Vec<String> = pulled
        .iter()
        .map(|source| {
            std::path::Path::new(&source.name)
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn pulls_dotted_sibling() {
    // `helpers.Util.run(…)` stages `helpers/Util.as`.
    let dir = scratch_dir("dotted");
    std::fs::create_dir_all(dir.join("helpers")).unwrap();
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() {\n trace(helpers.Util.run());\n}\n}\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("helpers/Util.as"),
        "package helpers {\npublic class Util {\npublic static function run():int { return 1; }\n}\n}\n",
    )
    .unwrap();
    let path = source_path(&dir);
    let pulled = stage_sibling_sources(&[root(&dir, "Main.as")], &path);
    assert_eq!(pulled_names(&pulled), vec!["Util.as".to_string()]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn pulls_wildcard_import_sibling() {
    // `import helpers.*;` + bare `Util` stages `helpers/Util.as`.
    let dir = scratch_dir("wildcard");
    std::fs::create_dir_all(dir.join("helpers")).unwrap();
    std::fs::write(
        dir.join("Main.as"),
        "package {\nimport helpers.*;\npublic class Main {\npublic function run():void {\n var u:Util = new Util();\n}\n}\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("helpers/Util.as"),
        "package helpers {\npublic class Util {\npublic function Util() {}\n}\n}\n",
    )
    .unwrap();
    let path = source_path(&dir);
    let pulled = stage_sibling_sources(&[root(&dir, "Main.as")], &path);
    assert_eq!(pulled_names(&pulled), vec!["Util.as".to_string()]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn pulls_namespace_sibling() {
    // `use namespace nsA` stages `nsA.as`.
    let dir = scratch_dir("namespace");
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() {\n use namespace nsA;\n trace(\"x\");\n}\n}\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("nsA.as"), "package {\npublic namespace nsA;\n}\n").unwrap();
    let path = source_path(&dir);
    let pulled = stage_sibling_sources(&[root(&dir, "Main.as")], &path);
    assert_eq!(pulled_names(&pulled), vec!["nsA.as".to_string()]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn pulls_transitively() {
    // Pulled siblings pull their own references (fixpoint).
    let dir = scratch_dir("transitive");
    std::fs::create_dir_all(dir.join("helpers")).unwrap();
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() {\n trace(helpers.Util.run());\n}\n}\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("helpers/Util.as"),
        "package helpers {\nimport helpers.Sub;\npublic class Util {\npublic static function run():int { return Sub.one(); }\n}\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("helpers/Sub.as"),
        "package helpers {\npublic class Sub {\npublic static function one():int { return 1; }\n}\n}\n",
    )
    .unwrap();
    let path = source_path(&dir);
    let pulled = stage_sibling_sources(&[root(&dir, "Main.as")], &path);
    assert_eq!(
        pulled_names(&pulled),
        vec!["Sub.as".to_string(), "Util.as".to_string()]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn skips_missing_and_external() {
    // Unresolvable names and framework/player QNames never stage (no
    // failed-compile fallout from stray probes).
    let dir = scratch_dir("skipped");
    std::fs::write(
        dir.join("Main.as"),
        "package {\nimport flash.display.Sprite;\npublic class Main extends Sprite {\npublic function Main() {\n trace(noSuchFile.Here.run() + flash.utils.getTimer());\n}\n}\n}\n",
    )
    .unwrap();
    let path = source_path(&dir);
    let pulled = stage_sibling_sources(&[root(&dir, "Main.as")], &path);
    assert!(pulled.is_empty(), "nothing staged: {pulled:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn included_file_is_not_pulled() {
    // `Helper` is referenced bare, but Helper.as is spliced into
    // Main by the include after the package block: the reference
    // inlines it (`Parser.java:4756`, `Source.addFileIncludes`), so
    // the pull must not stage it as its own unit. A genuinely
    // external sibling referenced the same way still pulls.
    let dir = scratch_dir("included");
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() {\n trace(new Helper().greet() + new Other().greet());\n}\n}\n}\ninclude \"Helper.as\";\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Helper.as"),
        "class Helper {\npublic function greet():String { return \"hi\"; }\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Other.as"),
        "package {\npublic class Other {\npublic function greet():String { return \"other\"; }\n}\n}\n",
    )
    .unwrap();
    let path = source_path(&dir);
    let pulled = stage_sibling_sources(&[root(&dir, "Main.as")], &path);
    assert_eq!(pulled_names(&pulled), vec!["Other.as".to_string()]);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn never_stages_twice() {
    // The target's own QName resolving to itself is not re-staged.
    let dir = scratch_dir("self");
    std::fs::write(
        dir.join("Main.as"),
        "package {\npublic class Main {\npublic function Main() {\n trace(1);\n}\n}\n}\n",
    )
    .unwrap();
    let path = source_path(&dir);
    let pulled = stage_sibling_sources(&[root(&dir, "Main.as")], &path);
    assert!(pulled.is_empty(), "nothing staged: {pulled:?}");
    std::fs::remove_dir_all(&dir).ok();
}

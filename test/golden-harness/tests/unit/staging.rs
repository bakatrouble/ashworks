//! Corpus staging-plan tests (`root:`/`sib:` flags): pure path/glob
//! helpers plus `Case::staged_files` over a scratch SDK tree
//! (public API only).

use golden_harness::corpus::{Case, glob_match, normalize_rel, rel_diff, segment_match};
use std::path::PathBuf;

fn case(src: &'static str, flags: &'static str) -> Case {
    Case {
        name: "probe",
        tier: 1,
        kind: "mxml",
        src,
        flags,
    }
}

#[test]
fn normalize_rel_folds_and_rejects_escapes() {
    assert_eq!(normalize_rel("a/b/../c").as_deref(), Some("a/c"));
    assert_eq!(normalize_rel("a/./b").as_deref(), Some("a/b"));
    assert_eq!(normalize_rel("a//b").as_deref(), Some("a/b"));
    assert_eq!(normalize_rel("../x"), None);
    assert_eq!(normalize_rel("a/../../x"), None);
    assert_eq!(normalize_rel("/abs/x"), None);
    assert_eq!(normalize_rel("a/b/..").as_deref(), Some("a"));
}

#[test]
fn rel_diff_uses_dotdot_for_remainder() {
    assert_eq!(rel_diff("pkg/views", "pkg/shared.jpg"), "../shared.jpg");
    assert_eq!(
        rel_diff("pkg/views", "pkg/views/styleTest/A.as"),
        "styleTest/A.as"
    );
    assert_eq!(rel_diff("", "a/b"), "a/b");
    assert_eq!(rel_diff("a/b", "a/b"), "");
    assert_eq!(rel_diff("a/b/c", "x/y"), "../../../x/y");
}

#[test]
fn segment_and_glob_matching() {
    assert!(segment_match("*.as", "Main.as"));
    assert!(!segment_match("*.as", "Main.mxml"));
    assert!(segment_match("a*c", "abbbc"));
    assert!(!segment_match("a*c", "ab"));
    assert!(glob_match("styleTest/*.as", "styleTest/A.as"));
    assert!(!glob_match("styleTest/*.as", "styleTest/sub/A.as"));
    assert!(glob_match("views/**/*.as", "views/a/b/C.as"));
    assert!(glob_match("views/**/*.as", "views/C.as"));
    assert!(!glob_match("views/*.as", "views/C.asx"));
}

#[test]
fn staged_rel_src_honors_root_prefix() {
    let plain = case("pkg/views/Main.mxml", "");
    assert_eq!(plain.staged_rel_src(), "Main.mxml");
    let rooted = case("pkg/views/Main.mxml", "root:pkg");
    assert_eq!(rooted.staged_rel_src(), "views/Main.mxml");
}

#[test]
fn sibling_specs_parse_glob_and_dest() {
    let c = case(
        "pkg/views/Main.mxml",
        "root:pkg,sib:../shared.jpg,sib:styleTest/*.as=spark/views/styleTest,swf-order-unstable",
    );
    let specs = c.sibling_specs();
    assert_eq!(specs.len(), 2);
    assert_eq!(specs[0].glob, "../shared.jpg");
    assert_eq!(specs[0].dest, None);
    assert_eq!(specs[1].glob, "styleTest/*.as");
    assert_eq!(specs[1].dest, Some("spark/views/styleTest"));
}

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]
fn scratch_sdk() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("golden-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for rel in [
        "pkg/views/Main.mxml",
        "pkg/shared.jpg",
        "pkg/views/styleTest/A.as",
        "pkg/views/styleTest/B.as",
        "pkg/views/styleTest/C.txt",
        "pkg/views/fx1.fxg",
        "pkg/views/fx2.fxg",
    ] {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
    }
    dir
}

#[test]
fn staged_files_places_main_pkg_and_siblings() {
    let sdk = scratch_sdk();
    let c = case(
        "pkg/views/Main.mxml",
        "root:pkg,pkg:pkg/views,sib:../shared.jpg,sib:styleTest/*.as=spark/views/styleTest",
    );
    let files = c.staged_files(&sdk).expect("staging plan resolves");
    let dests: Vec<&str> = files.iter().map(|(_, dest)| dest.as_str()).collect();
    assert!(dests.contains(&"views/Main.mxml"), "{dests:?}");
    assert!(dests.contains(&"shared.jpg"), "{dests:?}");
    assert!(
        dests.contains(&"views/spark/views/styleTest/A.as"),
        "{dests:?}"
    );
    assert!(
        dests.contains(&"views/spark/views/styleTest/B.as"),
        "{dests:?}"
    );
    // C.txt does not match *.as; pkg fxg siblings land in pkg dir.
    assert!(!dests.iter().any(|d| d.contains("C.txt")), "{dests:?}");
    assert!(dests.contains(&"pkg/views/fx1.fxg"), "{dests:?}");
    assert!(dests.contains(&"pkg/views/fx2.fxg"), "{dests:?}");
    std::fs::remove_dir_all(&sdk).ok();
}

#[test]
fn staged_files_default_dest_follows_source_rel_path() {
    let sdk = scratch_sdk();
    let c = case(
        "pkg/views/Main.mxml",
        "root:pkg,sib:styleTest/*.as,sib:../shared.jpg",
    );
    let files = c.staged_files(&sdk).expect("staging plan resolves");
    let dests: Vec<&str> = files.iter().map(|(_, dest)| dest.as_str()).collect();
    assert!(dests.contains(&"views/styleTest/A.as"), "{dests:?}");
    assert!(dests.contains(&"shared.jpg"), "{dests:?}");
    std::fs::remove_dir_all(&sdk).ok();
}

#[test]
fn staged_files_missing_sibling_is_an_error() {
    let sdk = scratch_sdk();
    let c = case("pkg/views/Main.mxml", "root:pkg,sib:nope/*.as");
    let err = c.staged_files(&sdk).expect_err("missing sibling must fail");
    assert!(err.contains("sib:nope/*.as"), "{err}");
    std::fs::remove_dir_all(&sdk).ok();
}

#[cfg(unix)]
#[test]
fn staged_files_cyclic_sibling_symlink_terminates_once() {
    let sdk = std::env::temp_dir().join(format!("golden-stage-cycle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sdk);
    let style = sdk.join("pkg/views/styleTest");
    std::fs::create_dir_all(style.join("sub")).expect("scratch dirs");
    for rel in ["pkg/views/Main.mxml", "pkg/views/styleTest/A.as"] {
        let path = sdk.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
    }
    // styleTest/loop -> styleTest: the recursive sib enumeration
    // must visit the canonical directory once, not descend forever.
    std::os::unix::fs::symlink(&style, style.join("loop")).expect("cyclic symlink");

    let c = case("pkg/views/Main.mxml", "root:pkg,sib:styleTest/*.as");
    let files = c.staged_files(&sdk).expect("staging plan resolves");
    let dests: Vec<&str> = files.iter().map(|(_, dest)| dest.as_str()).collect();
    assert_eq!(
        dests
            .iter()
            .filter(|d| **d == "views/styleTest/A.as")
            .count(),
        1,
        "{dests:?}"
    );
    let _ = std::fs::remove_dir_all(&sdk);
}

#[test]
fn staged_files_dest_escape_is_an_error() {
    let sdk = scratch_sdk();
    // No root: main at workdir root, `../shared.jpg` would escape.
    let c = case("pkg/views/Main.mxml", "sib:../shared.jpg");
    let err = c.staged_files(&sdk).expect_err("escaping dest must fail");
    assert!(err.contains("escapes workdir"), "{err}");
    std::fs::remove_dir_all(&sdk).ok();
}

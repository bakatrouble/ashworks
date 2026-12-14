//! `stage_source_path_properties` tests: `.properties` files directly
//! under a source-path entry are staged; everything else is not.

use flex_compiler_core::SourcePath;
use mxmlc_cli::staging::env;

#[test]
fn source_path_properties_direct_children_only() {
    let base = std::env::temp_dir().join(format!(
        "staging_src_props_{}_{}",
        std::process::id(),
        "direct"
    ));
    let first = base.join("first");
    let second = base.join("second");
    let nested = first.join("nested");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    // A directory whose name ends in `.properties` is not a file.
    std::fs::create_dir_all(first.join("fake.properties")).unwrap();

    for name in [
        "MyBundle.properties",
        "Other.PROPERTIES",
        "note.txt",
        "bundle.properties.bak",
        "noext",
    ] {
        std::fs::write(first.join(name), "key=value\n").unwrap();
    }
    std::fs::write(nested.join("Deep.properties"), "key=deep\n").unwrap();
    std::fs::write(second.join("Second.properties"), "key=second\n").unwrap();

    let missing = base.join("does-not-exist");
    let source_path = SourcePath {
        directories: vec![
            first.to_string_lossy().into_owned(),
            missing.to_string_lossy().into_owned(),
            second.to_string_lossy().into_owned(),
            // Duplicate entry: staged paths are de-duplicated.
            first.to_string_lossy().into_owned(),
        ],
        allow_overlap: false,
    };

    let staged = env::stage_source_path_properties(&source_path);
    std::fs::remove_dir_all(&base).ok();

    // Per-entry sorted, entries in source-path order; only direct
    // `.properties` file children qualify.
    assert_eq!(
        staged,
        vec![
            first.join("MyBundle.properties"),
            first.join("Other.PROPERTIES"),
            second.join("Second.properties"),
        ],
        "{staged:?}"
    );
}

#[test]
fn source_path_properties_empty_and_missing_dirs() {
    let base = std::env::temp_dir().join(format!(
        "staging_src_props_{}_{}",
        std::process::id(),
        "empty"
    ));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("note.txt"), "not a bundle").unwrap();

    let source_path = SourcePath {
        directories: vec![
            base.to_string_lossy().into_owned(),
            base.join("missing").to_string_lossy().into_owned(),
        ],
        allow_overlap: false,
    };
    let staged = env::stage_source_path_properties(&source_path);
    std::fs::remove_dir_all(&base).ok();
    assert!(staged.is_empty(), "{staged:?}");
}

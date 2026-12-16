//! Slice 30: bundled single-pass metadata extraction
//! (`class_metadata_all_from_library_swf` / `..._from_swc`) must
//! equal the four separate readers (Mixin presence,
//! AccessibilityClass implementation map, ResourceBundle
//! positional map, RemoteClass alias map) on every reference
//! library payload. Skipped when no SDK is present.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use flex_swc::{
    SwcArchive, class_metadata_all_from_library_swf, class_metadata_all_from_swc,
    class_metadata_map_from_library_swf, class_metadata_presence_from_library_swf,
};

fn sdk_libs_dir() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(home) = std::env::var("FLEX_HOME") {
        candidates.push(PathBuf::from(home).join("frameworks/libs"));
    }
    candidates.push(PathBuf::from(
        "/home/user/Applications/apache-flex-sdk-4.16.1-bin/frameworks/libs",
    ));
    candidates.into_iter().find(|p| p.is_dir())
}

#[test]
fn bundled_metadata_matches_individual_readers_over_reference_libs() {
    let Some(libs) = sdk_libs_dir() else {
        eprintln!("SKIP bundled_metadata_matches_individual_readers_over_reference_libs: no SDK");
        return;
    };
    let mut swcs: Vec<PathBuf> = std::fs::read_dir(&libs)
        .expect("libs dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "swc"))
        .collect();
    swcs.sort();
    assert!(!swcs.is_empty(), "SDK libs dir has no swc?");
    let mut saw_mixin = false;
    for swc in &swcs {
        let archive = SwcArchive::open(swc).expect("open swc");
        let Some(bytes) = archive.library_bytes(flex_swc::LIBRARY_SWF) else {
            continue;
        };
        let bundled = class_metadata_all_from_library_swf(bytes);
        // Individual readers, byte-identical inputs.
        let mixins: HashSet<String> = class_metadata_presence_from_library_swf(bytes, "Mixin");
        let accessibility: HashMap<String, String> = class_metadata_map_from_library_swf(
            bytes,
            "AccessibilityClass",
            Some("implementation"),
        );
        let resource_bundles: HashMap<String, String> =
            class_metadata_map_from_library_swf(bytes, "ResourceBundle", None);
        let remote_classes: HashMap<String, String> =
            class_metadata_map_from_library_swf(bytes, "RemoteClass", Some("alias"));
        assert_eq!(
            bundled.mixins,
            mixins,
            "mixins differ for {}",
            swc.display()
        );
        assert_eq!(
            bundled.accessibility,
            accessibility,
            "accessibility differs for {}",
            swc.display()
        );
        assert_eq!(
            bundled.resource_bundles,
            resource_bundles,
            "resource bundles differ for {}",
            swc.display()
        );
        assert_eq!(
            bundled.remote_classes,
            remote_classes,
            "remote classes differ for {}",
            swc.display()
        );
        saw_mixin |= !mixins.is_empty();
    }
    assert!(saw_mixin, "framework libs should carry [Mixin] metadata");

    // Path wrapper: same result via the `.swc` entry point.
    let framework = libs.join("framework.swc");
    if framework.is_file() {
        let via_path = class_metadata_all_from_swc(Path::new(&framework)).expect("path open");
        let archive = SwcArchive::open(&framework).expect("open framework");
        let bytes = archive
            .library_bytes(flex_swc::LIBRARY_SWF)
            .expect("library.swf");
        let via_bytes = class_metadata_all_from_library_swf(bytes);
        assert_eq!(via_path.mixins, via_bytes.mixins);
        assert_eq!(via_path.accessibility, via_bytes.accessibility);
        assert_eq!(via_path.resource_bundles, via_bytes.resource_bundles);
        assert_eq!(via_path.remote_classes, via_bytes.remote_classes);
    }
}

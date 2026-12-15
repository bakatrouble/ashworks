//! Java probe adaptations for `compres-swc-probe`: `SwcFeatures` flag
//! accessors, `Versions` fields, `SwcComponent` 3-arg ctor + setters,
//! `SwcScript` fields, and `SwcLazyReadArchive.load` on a real archive
//! plus the corrupt-short-file arm (`SwcLazyReadArchive.java:62-95`,
//! `SwcFeatures.java:27-85`, `Versions.java:29-96`,
//! `SwcComponent.java:38-105`, `SwcScript.java:52-72`).

use std::io::Cursor;

use flex_swc::{
    ArchiveError, SwcArchive, SwcComponent, SwcFeatures, SwcScript, Versions, parse_catalog_xml,
};

use super::support::{SAMPLE, fixture_swc};

#[test]
fn features_flag_setters_round_trip() {
    // Java probe sets all five flags true; the Rust model is plain
    // fields (one bool per `CatalogReader.FeatureReader` switch).
    let features = SwcFeatures {
        components: true,
        files: true,
        debug: true,
        external_deps: true,
        script_deps: true,
    };
    assert!(features.components);
    assert!(features.files);
    assert!(features.debug);
    assert!(features.external_deps);
    assert!(features.script_deps);
}

#[test]
fn versions_fields_round_trip() {
    // `Versions.setFlexVersion/setFlexBuild/setMinimumVersion` +
    // `getMinimumVersionString` (string form; the packed-int getter
    // has no Rust equivalent — recorded in probe-adaptation.md).
    let versions = Versions {
        flex_version: Some("4.16.1".to_string()),
        flex_build: Some("build1".to_string()),
        minimum_version: Some("4.0.0".to_string()),
        ..Default::default()
    };
    assert_eq!(versions.flex_version.as_deref(), Some("4.16.1"));
    assert_eq!(versions.flex_build.as_deref(), Some("build1"));
    assert_eq!(versions.minimum_version.as_deref(), Some("4.0.0"));
    assert_eq!(versions.lib_version, None);
}

#[test]
fn component_ctor_and_setters_round_trip() {
    // `SwcComponent(className, name, uri)` + `setIcon/setDocs/setPreview`.
    let component = SwcComponent {
        class_name: "lib.Foo".to_string(),
        name: Some("Foo".to_string()),
        uri: Some("uri:lib".to_string()),
        icon: Some("icon.png".to_string()),
        docs: Some("docs".to_string()),
        preview: Some("preview.png".to_string()),
    };
    assert_eq!(component.class_name, "lib.Foo");
    assert_eq!(component.name.as_deref(), Some("Foo"));
    assert_eq!(component.uri.as_deref(), Some("uri:lib"));
    assert_eq!(component.icon.as_deref(), Some("icon.png"));
    assert_eq!(component.docs.as_deref(), Some("docs"));
    assert_eq!(component.preview.as_deref(), Some("preview.png"));
}

#[test]
fn component_icon_docs_preview_parse_from_catalog() {
    let xml = "<swc><components>\
        <component className=\"lib.Foo\" name=\"Foo\" uri=\"uri:lib\" \
        icon=\"icon.png\" docs=\"docs\" preview=\"preview.png\" />\
        </components></swc>";
    let catalog = parse_catalog_xml(xml).unwrap();
    let component = &catalog.components["lib.Foo"];
    assert_eq!(component.name.as_deref(), Some("Foo"));
    assert_eq!(component.uri.as_deref(), Some("uri:lib"));
    assert_eq!(component.icon.as_deref(), Some("icon.png"));
    assert_eq!(component.docs.as_deref(), Some("docs"));
    assert_eq!(component.preview.as_deref(), Some("preview.png"));
}

#[test]
fn script_fields_round_trip() {
    // `SwcScript(library, name, defs, deps, modtime, signatureChecksum)`
    // accessors `getName/getLastModified/getSignatureChecksum` and the
    // definition iterator (defs). The bytecode-attach arm
    // (`setCompilationUnit`) has no Rust equivalent — see
    // probe-adaptation.md.
    let script = SwcScript {
        name: "lib/Foo".to_string(),
        modtime: 0,
        signature_checksum: None,
        defs: vec!["lib.Foo".to_string()],
        deps: Vec::new(),
    };
    assert_eq!(script.name, "lib/Foo");
    assert_eq!(script.modtime, 0);
    assert_eq!(script.signature_checksum, None);
    assert_eq!(script.defs, vec!["lib.Foo".to_string()]);
}

#[test]
fn lazy_archive_loads_real_swc_entries() {
    // `SwcLazyReadArchive.load()` fills `files` with one entry per zip
    // member; the Rust eager port exposes the same entry set.
    let bytes = fixture_swc(SAMPLE, true);
    let archive = SwcArchive::from_reader(Cursor::new(bytes), "probe.swc".to_string()).unwrap();
    assert_eq!(archive.entry_names(), vec!["catalog.xml", "library.swf"]);
    let catalog = archive.parse_catalog().unwrap();
    assert_eq!(catalog.script_count(), 1);
    assert_eq!(catalog.files.len(), 1);
}

#[test]
fn short_corrupt_file_is_files_not_read() {
    // Java `ZipFile` cannot seek a sub-EOCD file: `Negative seek
    // offset`, wrapped in `SwcException.FilesNotRead`
    // ("unable to read files: ${message}"). The probe's corrupt
    // payload is the 14-byte text "not a zip file".
    let path =
        std::env::temp_dir().join(format!("flex-swc-probe-corrupt-{}.swc", std::process::id()));
    std::fs::write(&path, b"not a zip file").unwrap();
    let err = SwcArchive::open(&path).expect_err("short corrupt file must fail");
    let _ = std::fs::remove_file(&path);
    assert!(matches!(err, ArchiveError::Unreadable(_)), "{err:?}");
    assert_eq!(
        err.to_string(),
        "unable to read files: Negative seek offset"
    );
}

//! Java probe adaptations for the swcpack slice (`swc-probe`,
//! `zip-probe`): `SwcFeatures` catalog flags
//! (`CatalogReader.java:223-252`, `SwcFeatures.java:27-85`),
//! `SwcDynamicArchive`/`SwcWriteOnlyArchive` put/save/load
//! (`SwcDynamicArchive.java:80-122,128-202,239-249`,
//! `SwcWriteOnlyArchive.java:58-109`) and `ZipOutputStream`'s
//! default DEFLATED method (`ZipOutputStream.java:78,93,437-442`).
//!
//! Already covered on master and not duplicated here: feature
//! setters as struct fields (`probe_adapt.rs`), versions/digest/
//! dep-id parsing (`catalog_parse.rs`, `catalog_writer.rs`,
//! `digest_rsl.rs`), STORED/DEFLATED read-back and directory-entry
//! skipping (`probe_zip.rs`, `archive_entries.rs`), ASI CRC
//! validation including the archive gate (`reference_errors.rs`,
//! `probe_resid.rs`). Directory/write-only archive types, the
//! packed minimum-version getter, `SwcFile` `$`-names and the
//! zip extra-field write API have no Rust equivalents — recorded
//! in `docs/workflow/probe-adaptation.md`.

use std::io::Cursor;

use flex_swc::SwcArchive;
use flex_swc::parse_catalog_xml;
use flex_swc::write::{CatalogScript, assemble_archive};

#[test]
fn all_five_feature_elements_parse_true() {
    // Java `CatalogReader.FeatureReader` switches on the element
    // name (`:229-247`): each of the five `<feature-*>` elements
    // sets its `SwcFeatures` flag true. The probe drives the same
    // five setters directly (`SwcProbe.java:21-27`); here the
    // reader arms are pinned, in both self-closed and paired
    // element forms.
    let xml = "<swc><features>\
        <feature-components />\
        <feature-files></feature-files>\
        <feature-debug />\
        <feature-external-deps />\
        <feature-script-deps />\
        </features></swc>";
    let catalog = parse_catalog_xml(xml).expect("catalog parses");
    assert!(catalog.features.components);
    assert!(catalog.features.files);
    assert!(catalog.features.debug);
    assert!(catalog.features.external_deps);
    assert!(catalog.features.script_deps);
    assert!(catalog.unknown_features.is_empty());
}

fn sample_archive_bytes() -> Vec<u8> {
    let scripts = [CatalogScript {
        name: "lib/Foo".to_string(),
        modtime: 1_510_700_000_000,
        signature_checksum: None,
        defs: vec!["lib:Foo".to_string()],
        deps: Vec::new(),
    }];
    assemble_archive(
        &scripts,
        &[],
        &[],
        &[],
        &["lib/Foo".to_string()],
        "lib.Foo",
        &[("lib/a.txt".to_string(), b"library data".to_vec())],
    )
}

#[test]
fn assemble_round_trips_through_archive() {
    // `SwcDynamicArchive.putFile(path, data, mod)` fills the entry
    // map (`SwcDynamicArchive.java:239-249`), `save()` writes it
    // (`:128-202`) and `load()`/`getFile` read it back (`:80-122,
    // 224-227`); `SwcWriteOnlyArchive` is the same put+save over a
    // stream (`SwcWriteOnlyArchive.java:58-109`). The port's
    // equivalents are `assemble_archive` (write) and
    // `SwcArchive` (read): every member survives, nested paths
    // included, from both a stream and a file path
    // (`getLocation()` is the path, `SwcDynamicArchive.java:72-75`).
    let bytes = sample_archive_bytes();

    let archive =
        SwcArchive::from_reader(Cursor::new(bytes.clone()), "dyn.swc".to_string()).expect("open");
    assert_eq!(archive.location, "dyn.swc");
    assert_eq!(
        archive.entry_names(),
        vec!["catalog.xml", "lib/a.txt", "library.swf"]
    );
    assert_eq!(
        archive.library_bytes("lib/a.txt"),
        Some(b"library data".as_slice())
    );
    let catalog = archive.parse_catalog().expect("catalog parses");
    assert_eq!(catalog.script_count(), 1);

    // File-backed arm (`new SwcDynamicArchive(path)` + `save()` +
    // `load()`, `SwcProbe.java:63-67`): `open` retains the path as
    // the location and exposes the same entries.
    let path = std::env::temp_dir().join(format!("flex-swc-swcpack-{}.swc", std::process::id()));
    std::fs::write(&path, &bytes).unwrap();
    let from_file = SwcArchive::open(&path).expect("open file");
    assert_eq!(from_file.location, path.to_string_lossy().into_owned());
    assert_eq!(
        from_file.library_bytes("lib/a.txt"),
        Some(b"library data".as_slice())
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn assembled_entries_use_deflated_method() {
    // `ZipOutputStream` defaults to DEFLATED
    // (`ZipOutputStream.java:93`, `setMethod` doc `:437-442`);
    // `SwcDynamicArchive.save` relies on that default for every
    // entry (`SwcDynamicArchive.java:149-155`). The port's write
    // path does the same: catalog, library and payload entries
    // are all deflated.
    let bytes = sample_archive_bytes();
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    assert_eq!(zip.len(), 3);
    for i in 0..zip.len() {
        let entry = zip.by_index(i).expect("entry");
        let name = entry.name().expect("entry name").into_owned();
        assert_eq!(
            entry.compression(),
            zip::CompressionMethod::Deflated,
            "{name}"
        );
    }
}

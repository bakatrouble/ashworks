//! Archive entry access (`SwcDynamicArchive` / `SwcFile.java`):
//! nested entry paths, catalog `<file>` modtimes feeding
//! `SwcFile.lastModified`, STORED/DEFLATED zip entry round-trips and
//! the empty-archive edge.

use std::io::{Cursor, Write as _};

use flex_swc::{ArchiveError, SwcArchive, parse_catalog_xml};

use super::support::SAMPLE;

/// Zip `entries` (name, bytes, compression) into one archive image.
fn zip_with(entries: &[(&str, &[u8], zip::CompressionMethod)]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        for (name, data, method) in entries {
            let opts = zip::write::SimpleFileOptions::default().compression_method(*method);
            writer.start_file(*name, opts).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }
    buf.into_inner()
}

/// `SwcArchive.getFiles` / `SwcDynamicArchive.getFile(path)`
/// (`SwcDynamicArchive.java:211-226`) expose every zip member by
/// path, nested ones included; a missing path has no entry (the
/// lazy `SwcFile.createVirtualFile` turns that absence into
/// `SwcException.MissingFile`, `SwcFile.java:50-58`).
#[test]
fn nested_entries_are_addressable_and_missing_ones_are_absent() {
    let bytes = zip_with(&[
        (
            "catalog.xml",
            SAMPLE.as_bytes(),
            zip::CompressionMethod::Deflated,
        ),
        (
            "library.swf",
            b"swf-bytes",
            zip::CompressionMethod::Deflated,
        ),
        ("lib/a.txt", b"aaa", zip::CompressionMethod::Deflated),
        ("lib/d.txt", b"ddd", zip::CompressionMethod::Stored),
    ]);
    let archive = SwcArchive::from_reader(Cursor::new(bytes), "probe.swc".to_string()).unwrap();
    assert_eq!(
        archive.entry_names(),
        vec!["catalog.xml", "lib/a.txt", "lib/d.txt", "library.swf"]
    );
    assert_eq!(archive.library_bytes("lib/a.txt"), Some(b"aaa".as_slice()));
    assert_eq!(archive.library_bytes("lib/d.txt"), Some(b"ddd".as_slice()));
    assert_eq!(archive.library_bytes("lib/missing.txt"), None);
    assert_eq!(archive.catalog_bytes(), Some(SAMPLE.as_bytes()));
}

/// `SwcFile` takes its `lastModified` from the catalog `<file mod>`
/// attribute (`SwcFile.java:42-48,126-129`), not from the zip entry
/// header — the catalog record is what `getFile(...).size()` callers
/// pair with the lazy archive lookup.
#[test]
fn catalog_file_records_carry_path_and_modtime() {
    let xml = "<swc><files>\
        <file path=\"lib/a.txt\" mod=\"111\" />\
        <file path=\"lib/d.txt\" mod=\"222\" />\
        </files></swc>";
    let catalog = parse_catalog_xml(xml).expect("catalog parses");
    assert_eq!(catalog.files.len(), 2);
    assert_eq!(catalog.files["lib/a.txt"].path, "lib/a.txt");
    assert_eq!(catalog.files["lib/a.txt"].modtime, 111);
    assert_eq!(catalog.files["lib/d.txt"].path, "lib/d.txt");
    assert_eq!(catalog.files["lib/d.txt"].modtime, 222);
}

/// STORED entries round-trip byte-exact and DEFLATED entries inflate
/// back to their payload (Java `ZipOutputStream` STORED/DEFLATED
/// paths, `ZipOutputStream.java:376-410,448-470`): the archive
/// reader must not care which method a member used.
#[test]
fn stored_and_deflated_entries_round_trip() {
    let payload = b"stored payload bytes";
    let bytes = zip_with(&[
        (
            "catalog.xml",
            SAMPLE.as_bytes(),
            zip::CompressionMethod::Deflated,
        ),
        ("stored.txt", payload, zip::CompressionMethod::Stored),
        ("plain.txt", payload, zip::CompressionMethod::Deflated),
    ]);
    let archive = SwcArchive::from_reader(Cursor::new(bytes), "probe.swc".to_string()).unwrap();
    assert_eq!(
        archive.library_bytes("stored.txt"),
        Some(payload.as_slice())
    );
    assert_eq!(archive.library_bytes("plain.txt"), Some(payload.as_slice()));
}

/// Finishing a zip with no entries is valid (Java `finish()`/`close()`
/// on an untouched `ZipOutputStream` writes just the end record,
/// `ZipOutputStream.java:300-326`): the archive opens with no
/// entries, and the missing catalog surfaces as `CatalogMissing`
/// (`SwcException.CatalogNotFound`).
#[test]
fn empty_archive_opens_and_reports_missing_catalog() {
    let mut buf = Cursor::new(Vec::new());
    {
        let writer = zip::ZipWriter::new(&mut buf);
        writer.finish().unwrap();
    }
    let archive = SwcArchive::from_reader(Cursor::new(buf.into_inner()), "empty.swc".to_string())
        .expect("empty zip opens");
    assert!(archive.entry_names().is_empty());
    assert!(matches!(
        archive.parse_catalog(),
        Err(ArchiveError::CatalogMissing)
    ));
}

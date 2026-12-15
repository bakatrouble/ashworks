//! Java-derived SWC zip semantics (zip-io probe adaptation).
//!
//! Java references (`modules/compiler/src/java/flex2/compiler/swc/zip/`):
//! - `ZipFile.getInputStream(ZipEntry)`: unknown entry returns `null`
//!   (no data-offset record); `STORED` entries stream raw, `DEFLATED`
//!   entries stream through an inflater over a bounded range, any
//!   other method throws `UnsupportedZipCompression`.
//! - `Resource.compareTo`: orders by `getName()` and rejects
//!   non-`Resource` arguments; `getLastModified()` reports `0` when
//!   the resource does not exist or the stamp is negative.
//!
//! The Rust port loads entries into memory (`SwcArchive`), so the
//! unknown-entry arm is `library_bytes() == None` and entry ordering
//! is the name-sorted `entry_names()` (the `compareTo` order). The
//! bounded-stream dummy-byte arm, explicit-encoding `getString`,
//! `ZipFileHolder` lazy open, and `TextFile` (`memory://` URLs,
//! throwing `getInputStream`) have no Rust counterpart — recorded in
//! `docs/workflow/probe-adaptation.md`.

use std::io::{Cursor, Write as _};

use flex_swc::{ArchiveError, SwcArchive};

fn staged_zip() -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        // STORED entry (probe: "hello stored world").
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        writer.start_file("stored.txt", stored).unwrap();
        writer.write_all(b"hello stored world").unwrap();
        // DEFLATED entry (probe: repeated payload).
        let deflated = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file("deflated.txt", deflated).unwrap();
        writer
            .write_all(b"hello deflated world, repeated repeated repeated")
            .unwrap();
        writer.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn stored_and_deflated_entries_read_exact_bytes() {
    // ZipFile STORED raw stream and DEFLATED inflater stream both
    // deliver the entry payload byte-for-byte.
    let archive =
        SwcArchive::from_reader(Cursor::new(staged_zip()), "probe.swc".to_string()).expect("open");
    assert_eq!(
        archive.library_bytes("stored.txt"),
        Some(b"hello stored world".as_slice())
    );
    assert_eq!(
        archive.library_bytes("deflated.txt"),
        Some(b"hello deflated world, repeated repeated repeated".as_slice())
    );
}

#[test]
fn unknown_entry_is_none_not_a_panic() {
    // ZipFile.getInputStream returns null for an entry with no
    // data-offset record; the port's equivalent is `None`.
    let archive =
        SwcArchive::from_reader(Cursor::new(staged_zip()), "probe.swc".to_string()).expect("open");
    assert_eq!(archive.library_bytes("nope.txt"), None);
    assert_eq!(archive.catalog_bytes(), None);
}

#[test]
fn entry_names_are_name_ordered() {
    // Resource.compareTo orders by name; entry_names() exposes that
    // order regardless of archive insertion order (deflated entry
    // was written second but sorts first).
    let archive =
        SwcArchive::from_reader(Cursor::new(staged_zip()), "probe.swc".to_string()).expect("open");
    assert_eq!(archive.entry_names(), vec!["deflated.txt", "stored.txt"]);
}

#[test]
fn directory_entries_are_not_files() {
    // Resource.isDirectory entries carry no payload: the archive
    // skips directory records instead of listing them as files.
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        writer
            .add_directory("docs/", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer
            .start_file("catalog.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"<swc/>").unwrap();
        writer.finish().unwrap();
    }
    let archive = SwcArchive::from_reader(Cursor::new(buf.into_inner()), "dirs.swc".to_string())
        .expect("open");
    assert_eq!(archive.entry_names(), vec!["catalog.xml"]);
    assert_eq!(archive.library_bytes("docs/"), None);
}

#[test]
fn non_zip_and_tiny_inputs_are_typed_errors() {
    // ZipFile on a non-archive fails to seek/read the central
    // directory; the port distinguishes "not a SWC" (no EOCD) from
    // the tiny-file negative-seek fault Java reports.
    let not_zip = SwcArchive::from_reader(
        Cursor::new(b"this is not a zip archive at all, really".to_vec()),
        "bogus.swc".to_string(),
    );
    assert!(
        matches!(not_zip, Err(ArchiveError::NotASwc(_))),
        "got {not_zip:?}"
    );
    let tiny = SwcArchive::from_reader(Cursor::new(b"PK".to_vec()), "tiny.swc".to_string());
    assert!(
        matches!(
            tiny,
            Err(ArchiveError::NotASwc(_) | ArchiveError::Unreadable(_))
        ),
        "got {tiny:?}"
    );
}

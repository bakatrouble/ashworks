//! ZIP-backed SWC archives: entries, missing catalogs, SWF verification.

use std::io::{Cursor, Write as _};

use flex_swc::{ArchiveError, CATALOG_XML, LIBRARY_SWF, LibraryError, SwcArchive};

use super::support::{SAMPLE, fixture_swc};

#[test]
fn opens_zip_and_lists_entries() {
    let bytes = fixture_swc(SAMPLE, true);
    let archive = SwcArchive::from_reader(Cursor::new(bytes), "fixture.swc".to_string()).unwrap();
    assert_eq!(archive.entry_names(), vec!["catalog.xml", "library.swf"]);
    let catalog = archive.parse_catalog().unwrap();
    assert_eq!(catalog.script_count(), 1);
    let mem = archive.verify_library_swf(LIBRARY_SWF).unwrap();
    assert_eq!(mem.version, 9);
}

#[test]
fn missing_catalog_is_an_error() {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        writer
            .start_file("other.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"hi").unwrap();
        writer.finish().unwrap();
    }
    let archive =
        SwcArchive::from_reader(Cursor::new(buf.into_inner()), "empty.swc".to_string()).unwrap();
    assert!(matches!(
        archive.parse_catalog(),
        Err(ArchiveError::CatalogMissing)
    ));
    assert!(matches!(
        archive.verify_library_swf(LIBRARY_SWF),
        Err(LibraryError::Missing { .. })
    ));
    // `CATALOG_XML` names the entry `parse_catalog` requires.
    assert_eq!(CATALOG_XML, "catalog.xml");
}

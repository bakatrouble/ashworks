//! Untrusted-input limits: zip-bomb shapes (huge ratio, huge declared
//! sizes, excessive entry counts) are rejected before allocation.

use std::io::{Cursor, Write as _};

use flex_swc::{ArchiveError, SwcArchive};

fn zip_with(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }
    buf.into_inner()
}

fn open(bytes: Vec<u8>) -> Result<SwcArchive, ArchiveError> {
    SwcArchive::from_reader(Cursor::new(bytes), "bomb.swc".to_string())
}

#[test]
fn oversized_entry_rejected() {
    // 65 MiB of zeros deflates to ~64 KiB: classic zip-bomb ratio, one
    // byte-group over the per-entry cap.
    let zeros = vec![0u8; 65 * 1024 * 1024];
    let err = open(zip_with(&[("library.swf", zeros)])).expect_err("65 MiB entry must be rejected");
    assert!(matches!(err, ArchiveError::TooLarge(_)), "got {err}");
}

#[test]
fn total_size_rejected() {
    // Five 60 MiB entries: each legal alone, total over the 256 MiB cap.
    let entries: Vec<(String, Vec<u8>)> = (0..5)
        .map(|i| (format!("e{i}.bin"), vec![0u8; 60 * 1024 * 1024]))
        .collect();
    let refs: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(n, d)| (n.as_str(), d.clone()))
        .collect();
    let err = open(zip_with(&refs)).expect_err("over-total archive must be rejected");
    assert!(matches!(err, ArchiveError::TooLarge(_)), "got {err}");
}

#[test]
fn entry_count_rejected() {
    let entries: Vec<(String, Vec<u8>)> = (0..5000)
        .map(|i| (format!("e{i}.txt"), Vec::new()))
        .collect();
    let refs: Vec<(&str, Vec<u8>)> = entries
        .iter()
        .map(|(n, d)| (n.as_str(), d.clone()))
        .collect();
    let err = open(zip_with(&refs)).expect_err("over-count archive must be rejected");
    assert!(matches!(err, ArchiveError::TooLarge(_)), "got {err}");
}

#[test]
fn small_archive_still_opens() {
    let archive =
        open(zip_with(&[("catalog.xml", b"<swc/>".to_vec())])).expect("small archive opens");
    assert_eq!(archive.entry_names(), vec!["catalog.xml"]);
}

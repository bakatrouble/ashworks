//! Reference-shaped SWC faults: the `SwcNotLoaded` cause texts the
//! link-swc corpus pins (`SwcException_en.properties`), plus the ASI
//! extra-field CRC gate and the compiler-version gate.

use std::io::{Cursor, Write as _};

use flex_swc::{ArchiveError, SwcArchive, is_newer_lib_version, parse_catalog_xml, validate_extra};

use super::support::{SAMPLE, fixture_swc};

/// Zip an entry carrying a raw ASI extra block (`0x756e` tag, local only).
fn swc_with_extra(catalog: &str, asi_body: &[u8]) -> Vec<u8> {
    use zip::write::FullFileOptions;
    let mut buf = Cursor::new(Vec::new());
    {
        let mut opts = FullFileOptions::default();
        opts.add_extra_field(0x756e, asi_body.to_vec().into_boxed_slice(), false)
            .unwrap();
        let mut writer = zip::ZipWriter::new(&mut buf);
        writer.start_file("catalog.xml", opts).unwrap();
        writer.write_all(catalog.as_bytes()).unwrap();
        writer.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn asi_extra_with_bad_crc_fails_reference_shaped() {
    // Naive Unix ASI block (right tag, wrong shape): stored CRC
    // `0x03e803e8`, remaining data empty (CRC 0) — the reference
    // `AsiExtraField` throws `BadCRC("3e803e8", "0")`.
    let extra = [0x6eu8, 0x75, 0x04, 0x00, 0xe8, 0x03, 0xe8, 0x03];
    let bad = validate_extra(&extra).expect("bad ASI crc must be caught");
    assert_eq!(
        bad.to_string(),
        "bad CRC checksum in zip file of 3e803e8 instead of 0"
    );
}

#[test]
fn asi_extra_with_good_crc_passes() {
    // Well-formed ASI block: CRC over the remaining 10 bytes matches.
    let mut body = vec![0xa4u8, 0x81, 0x00, 0x00, 0x00, 0x00, 0xe8, 0x03, 0xe8, 0x03];
    let crc = crc32fast::hash(&body);
    let size = u16::try_from(4 + body.len()).expect("ASI fixture block stays tiny");
    let mut raw = vec![0x6eu8, 0x75];
    raw.extend_from_slice(&size.to_le_bytes());
    raw.extend_from_slice(&crc.to_le_bytes());
    raw.append(&mut body);
    assert!(validate_extra(&raw).is_none());
    // Re-split for the writer (header/size added by `add_extra_data`).
    let writer_body = &raw[4..];
    let archive = SwcArchive::from_reader(
        Cursor::new(swc_with_extra(SAMPLE, writer_body)),
        "ok.swc".to_string(),
    )
    .expect("valid ASI extra must open");
    assert!(archive.parse_catalog().is_ok());
}

#[test]
fn asi_extra_with_bad_crc_blocks_open() {
    let err = SwcArchive::from_reader(
        Cursor::new(swc_with_extra(SAMPLE, &[0xe8, 0x03, 0xe8, 0x03])),
        "bad.swc".to_string(),
    )
    .expect_err("bad ASI crc must block open");
    assert_eq!(
        err.to_string(),
        "unable to read files: bad CRC checksum in zip file of 3e803e8 instead of 0"
    );
}

#[test]
fn unknown_element_in_libraries_is_reference_shaped() {
    let catalog = SAMPLE.replace(
        "</libraries>",
        "  <frobnicate what=\"1\">hello</frobnicate>\n  </libraries>",
    );
    let err = parse_catalog_xml(&catalog).expect_err("unknown libraries child must fail");
    assert_eq!(
        err.to_string(),
        "unknown element frobnicate found in libraries section in catalog.xml."
    );
}

#[test]
fn empty_catalog_is_premature_end() {
    let archive =
        SwcArchive::from_reader(Cursor::new(fixture_swc("", false)), "bad.swc".to_string())
            .expect("empty zip opens");
    let err = archive
        .parse_catalog()
        .expect_err("empty catalog must fail");
    assert_eq!(err.to_string(), "Premature end of file.");
}

#[test]
fn missing_catalog_is_reference_shaped() {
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
        SwcArchive::from_reader(Cursor::new(buf.into_inner()), "bad.swc".to_string()).unwrap();
    let err = archive.parse_catalog().expect_err("no catalog must fail");
    assert_eq!(
        err.to_string(),
        "could not find catalog.xml within the SWC."
    );
    assert!(matches!(err, ArchiveError::CatalogMissing));
}

#[test]
fn text_file_is_not_a_swc() {
    let bytes = b"this is not a zip file at all, just text".to_vec();
    let err = SwcArchive::from_reader(Cursor::new(bytes), "libs/bad.swc".to_string())
        .expect_err("text must not open as zip");
    assert!(matches!(err, ArchiveError::NotASwc(_)));
    assert_eq!(err.to_string(), "libs/bad.swc is not a SWC file.");
}

#[test]
fn missing_def_id_is_reference_shaped() {
    let catalog = SAMPLE.replace("<def id=\"mx.controls:Button\" />", "<def />");
    let err = parse_catalog_xml(&catalog).expect_err("empty def must fail");
    assert_eq!(
        err.to_string(),
        "no value was found for required element id."
    );
}

#[test]
fn newer_lib_version_gates_warning() {
    assert!(is_newer_lib_version(Some("9.9")));
    assert!(is_newer_lib_version(Some("2.0")));
    assert!(!is_newer_lib_version(Some("1.2")));
    assert!(!is_newer_lib_version(Some("1.10")));
    assert!(!is_newer_lib_version(Some("1.0")));
    assert!(!is_newer_lib_version(None));
    assert!(!is_newer_lib_version(Some("bogus")));
}

//! `ashworks inspect` / `ashworks verify`: merged subcommands.
//! Inspect delegates verbatim to the `ash-inspect` library CLI
//! (magic-byte SWF/SWC detection, explicit `swc` aliases), verify
//! delegates to the `ash-verify` runner with its added `--help`.

use std::io::{Cursor, Write as _};

use super::{exit_n, run_flex_strs, scratch, write_file};

/// Minimal SWF with no ABC tags (FWS header, 1-bit RECT,
/// FileAttributes, SetBackgroundColor, ShowFrame, End).
fn manual_swf() -> Vec<u8> {
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(&[0x10, 0x88]);
    body.extend_from_slice(&[0x00, 0x18]);
    body.extend_from_slice(&[0x01, 0x00]);
    body.extend_from_slice(&[0x44, 0x11, 0x18, 0x00, 0x00, 0x00]);
    body.extend_from_slice(&[0x43, 0x02, 0xFF, 0xFF, 0xFF]);
    body.extend_from_slice(&[0x40, 0x00]);
    body.extend_from_slice(&[0x00, 0x00]);
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"FWS");
    out.push(10);
    let total = u32::try_from(8 + body.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

const CATALOG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<swc xmlns="http://www.adobe.com/flash/swccatalog/9">
  <versions>
    <swc version="1.2" />
    <flex version="4.16.1" build="20171115" minimumSupportedVersion="3.0.0" />
  </versions>
  <libraries>
    <library path="library.swf">
      <script name="mx.controls:Button" mod="1510700000000" signatureChecksum="42">
        <def id="mx.controls:Button" />
      </script>
    </library>
  </libraries>
</swc>"#;

#[expect(
    clippy::unwrap_used,
    reason = "fixture builder: constructed entries always write"
)]
fn synthetic_swc(library_swf: &[u8]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file("catalog.xml", opts).unwrap();
        writer.write_all(CATALOG.as_bytes()).unwrap();
        writer.start_file("library.swf", opts).unwrap();
        writer.write_all(library_swf).unwrap();
        writer.finish().unwrap();
    }
    buf.into_inner()
}

#[test]
fn inspect_help_and_dump_swf() {
    let (code, out, _) = run_flex_strs(&["inspect", "--help"]);
    assert_eq!(exit_n(code), 0);
    assert!(out.contains("ashworks inspect dump"), "{out}");

    let dir = scratch("inspect-swf");
    let swf = write_file(&dir, "Hello.swf", "");
    std::fs::write(&swf, manual_swf()).expect("write swf");
    let path = swf.to_string_lossy().into_owned();
    let (code, out, err) = run_flex_strs(&["inspect", "dump", &path]);
    assert_eq!(exit_n(code), 0, "{err}");
    assert!(out.contains("code=69 FileAttributes"), "{out}");
}

#[test]
fn inspect_auto_detects_swc_by_magic_and_keeps_swc_alias() {
    let dir = scratch("inspect-swc");
    // SWC bytes (PK zip) under a .swf name: detection is by magic.
    let swc_path = dir.join("library.swf");
    std::fs::write(&swc_path, synthetic_swc(&manual_swf())).expect("write swc");
    let path = swc_path.to_string_lossy().into_owned();

    let (code, out, err) = run_flex_strs(&["inspect", "dump", &path]);
    assert_eq!(exit_n(code), 0, "{err}");
    assert!(out.contains("catalog: ok"), "{out}");

    let (code, out, err) = run_flex_strs(&["inspect", "swc", "dump", &path]);
    assert_eq!(exit_n(code), 0, "{err}");
    assert!(out.contains("catalog: ok"), "{out}");
}

#[test]
fn verify_help_empty_clean_and_missing() {
    let (code, out, err) = run_flex_strs(&["verify", "--help"]);
    assert_eq!(exit_n(code), 0, "{err}");
    assert!(
        out.contains("Usage: ashworks verify <file.swf>..."),
        "{out}"
    );
    assert!(
        out.contains("Exit codes: 0 = no findings, 1 = findings present"),
        "{out}"
    );

    let (code, _out, err) = run_flex_strs(&["verify"]);
    assert_eq!(exit_n(code), 2);
    assert_eq!(err, "usage: ashworks verify <file.swf>...\n");

    let dir = scratch("verify");
    let swf = write_file(&dir, "Clean.swf", "");
    std::fs::write(&swf, manual_swf()).expect("write swf");
    let path = swf.to_string_lossy().into_owned();
    let (code, out, err) = run_flex_strs(&["verify", &path]);
    assert_eq!(exit_n(code), 0, "{err}");
    assert_eq!(out, "findings: 0\n");

    let missing = dir.join("missing.swf").to_string_lossy().into_owned();
    let (code, _out, err) = run_flex_strs(&["verify", &missing]);
    assert_eq!(exit_n(code), 2);
    assert!(err.starts_with(&format!("{missing}: swf: ")), "{err}");
}

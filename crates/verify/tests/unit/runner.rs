//! `ashworks verify` runner: exit codes 0/1/2 and the findings
//! summary line (the former standalone binary's contract).

use std::path::PathBuf;

use abc_verify::run;

/// Minimal SWF with no ABC tags (FWS header, 1-bit RECT, FileAttributes,
/// SetBackgroundColor, ShowFrame, End; length patched in).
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

fn run_files(files: &[PathBuf]) -> (u8, String, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = run(files, &mut out, &mut err);
    (code, out, err)
}

#[test]
fn no_files_is_usage_error_2() {
    let (code, out, err) = run_files(&[]);
    assert_eq!(code, 2);
    assert!(out.is_empty(), "{out}");
    assert_eq!(err, "usage: ashworks verify <file.swf>...\n");
}

#[test]
fn missing_file_is_error_2_without_summary() {
    let missing = PathBuf::from("--weird-missing.swf");
    let (code, out, err) = run_files(std::slice::from_ref(&missing));
    assert_eq!(code, 2);
    assert!(out.is_empty(), "{out}");
    assert!(err.starts_with("--weird-missing.swf: swf: "), "{err}");
}

#[test]
fn clean_swf_is_zero_findings_exit_0() {
    let path = std::env::temp_dir().join(format!(
        "ash-verify-clean-{}-{}.swf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::write(&path, manual_swf()).expect("write fixture");
    let (code, out, err) = run_files(std::slice::from_ref(&path));
    let _ = std::fs::remove_file(&path);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "findings: 0\n");
    assert!(err.is_empty(), "{err}");
}

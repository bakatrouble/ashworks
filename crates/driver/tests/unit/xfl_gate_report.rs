//! `lower_document_full_report` always returns a specific
//! diagnostic when it gates: the package parse error (entry +
//! message) or the lowering reason, never `None` without text.

use ash_driver::adapters::xfl::lower_document_full_report;

fn package(files: &[(&str, &str)]) -> (std::path::PathBuf, ash_xfl::XflPackage) {
    let dir = std::env::temp_dir().join(format!(
        "driver-xfl-gate-{}-{}",
        std::process::id(),
        files.len()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    for (name, text) in files {
        std::fs::write(dir.join(name), text).expect("write");
    }
    let package = ash_xfl::XflPackage::open(&dir).expect("open");
    (dir, package)
}

const EMPTY_DOC: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/"></DOMDocument>"#;

#[test]
fn malformed_publish_settings_reports_entry_and_parser_message() {
    let (dir, package) = package(&[
        ("DOMDocument.xml", EMPTY_DOC),
        ("PublishSettings.xml", "<flash_profiles><oops>"),
    ]);
    let doc = package.parse_document().expect("document");
    let (lowered, reason) = lower_document_full_report(
        &doc,
        &[],
        &package,
        &ash_resolve::abc_emit::EmitOptions::default(),
        None,
    );
    assert!(lowered.is_none());
    let reason = reason.expect("a reason is always reported");
    assert!(reason.contains("PublishSettings.xml"), "{reason}");
    assert!(reason.contains("xml error"), "{reason}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn document_without_timelines_reports_the_missing_element() {
    let (dir, package) = package(&[("DOMDocument.xml", EMPTY_DOC)]);
    let doc = package.parse_document().expect("document");
    let (lowered, reason) = lower_document_full_report(
        &doc,
        &[],
        &package,
        &ash_resolve::abc_emit::EmitOptions::default(),
        None,
    );
    assert!(lowered.is_none());
    let reason = reason.expect("a reason is always reported");
    assert!(reason.contains("no <timelines>"), "{reason}");
    let _ = std::fs::remove_dir_all(dir);
}

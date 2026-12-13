//! `XflPackage::document_package_name` derivation tests
//! (Slice A): basename minus `.xfl`/`.fla` suffix + `_fla`,
//! case verbatim. Corpus-stem cases assert the RULE output;
//! paired-dump equality holds for BreathCounter/superbellyV8
//! (verified in paired ABC dumps) but NOT EyeMakeup — the
//! extracted folder `EyeMakeupV1.xfl` yields rule output
//! `EyeMakeupV1_fla` while the paired package is
//! `eyeMakeupV1_fla` (authored-stem case lost in extraction;
//! documented override-required evidence, spec §8.3).

use super::xfl::scratch;
use flex_xfl::XflPackage;
use std::io::Write as _;
use std::path::Path;

fn folder_package(name: &str) -> XflPackage {
    let dir = scratch("pkgname").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    XflPackage::open(&dir).unwrap()
}

fn zip_package(file_name: &str) -> XflPackage {
    let dir = scratch("pkgname").join("zip");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(file_name);
    let mut buf = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        writer.start_file("DOMDocument.xml", opts).unwrap();
        writer.write_all(b"<DOMDocument/>").unwrap();
        writer.finish().unwrap();
    }
    std::fs::write(&path, buf).unwrap();
    XflPackage::open(Path::new(&path)).unwrap()
}

#[test]
fn folder_stems_derive_document_package() {
    // Paired-exact corpus stems (verified in paired ABC dumps).
    assert_eq!(
        folder_package("BreathCounter.xfl").document_package_name(),
        "BreathCounter_fla"
    );
    assert_eq!(
        folder_package("superbellyV8.xfl").document_package_name(),
        "superbellyV8_fla"
    );
    // Corpus ToggleHim package stem.
    assert_eq!(folder_package("Mod.xfl").document_package_name(), "Mod_fla");
    // No suffix: whole basename is the stem.
    assert_eq!(folder_package("plain").document_package_name(), "plain_fla");
}

#[test]
fn eyemakeup_rule_output_documents_case_mismatch() {
    // RULE output on the extracted corpus stem. The paired
    // package is `eyeMakeupV1_fla` (lowercase e) — derivation
    // from this extracted path cannot reproduce it; drivers
    // holding the authored `.fla` name must override.
    assert_eq!(
        folder_package("EyeMakeupV1.xfl").document_package_name(),
        "EyeMakeupV1_fla"
    );
    // The same rule over an authored-case path does reproduce it.
    assert_eq!(
        zip_package("eyeMakeupV1.fla").document_package_name(),
        "eyeMakeupV1_fla"
    );
}

#[test]
fn zip_and_folder_suffixes() {
    assert_eq!(
        zip_package("animtoolsV40.fla").document_package_name(),
        "animtoolsV40_fla"
    );
    assert_eq!(
        zip_package("BreathCounter.xfl").document_package_name(),
        "BreathCounter_fla"
    );
}

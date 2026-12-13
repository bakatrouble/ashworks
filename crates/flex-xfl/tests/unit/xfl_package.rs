//! `XflPackage` lookup tests: Windows-zip backslash
//! normalization and case-insensitive fallback (exact-case
//! first, folded-equal smallest on miss).

use super::xfl::{STAR_XML, SYMBOL_DOC, scratch, write_zip};
use flex_xfl::XflPackage;

#[test]
fn windows_zip_backslash_entries_resolve() {
    // Windows-created zips may carry `\` separators in entry names;
    // ingestion normalizes them to `/` so forward-slash reads and
    // symbol resolution behave as for folder packages.
    let dir = scratch("backslash-zip");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY\\Star.xml", STAR_XML.as_bytes()),
        ],
    );
    // The fixture must really carry a backslash entry name.
    let raw = std::fs::read(&path).unwrap();
    assert!(
        raw.windows(16).any(|w| w == b"LIBRARY\\Star.xml"),
        "fixture zip lacks backslash entry name"
    );
    let pkg = XflPackage::open(&path).unwrap();
    let entries = pkg.entries().unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"LIBRARY/Star.xml"), "entries: {names:?}");
    assert!(pkg.read("LIBRARY/Star.xml").is_ok());
    let doc = pkg.parse_document().unwrap();
    let symbols = pkg.resolve_symbols(&doc).unwrap();
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].name.as_deref(), Some("Star"));
}

#[test]
fn case_insensitive_fallback_resolves_lowercase_dir_package() {
    // Authored href is LIBRARY/Star.xml; on-disk dir is lowercase
    // library/star.xml (rezip/extraction case drift). Exact miss
    // falls back to the folded-equal entry.
    let dir = scratch("case-fold-dir");
    std::fs::write(dir.join("DOMDocument.xml"), SYMBOL_DOC).unwrap();
    std::fs::create_dir_all(dir.join("library")).unwrap();
    std::fs::write(dir.join("library/star.xml"), STAR_XML).unwrap();
    let pkg = XflPackage::open(&dir).unwrap();
    let doc = pkg.parse_document().unwrap();
    let symbols = pkg.resolve_symbols(&doc).unwrap();
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].name.as_deref(), Some("Star"));
}

#[test]
fn case_insensitive_fallback_resolves_lowercase_backslash_zip() {
    let dir = scratch("case-fold-zip");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("library\\Star.xml", STAR_XML.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    // Listing preserves authored (normalized-separator) case.
    let entries = pkg.entries().unwrap();
    assert!(entries.iter().any(|e| e.name == "library/Star.xml"));
    let doc = pkg.parse_document().unwrap();
    let symbols = pkg.resolve_symbols(&doc).unwrap();
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].name.as_deref(), Some("Star"));
}

#[test]
fn case_insensitive_ambiguity_smallest_wins_exact_first() {
    // Two entries differing only by case: exact-case lookup wins;
    // a third casing folds to the lexicographically smallest name.
    let dir = scratch("case-fold-ambig");
    std::fs::write(dir.join("DOMDocument.xml"), SYMBOL_DOC).unwrap();
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    std::fs::create_dir_all(dir.join("library")).unwrap();
    std::fs::write(dir.join("LIBRARY/Star.xml"), STAR_XML).unwrap();
    let other = STAR_XML.replace("name=\"Star\"", "name=\"OtherStar\"");
    std::fs::write(dir.join("library/star.xml"), other).unwrap();
    let pkg = XflPackage::open(&dir).unwrap();

    let exact = String::from_utf8(pkg.read("LIBRARY/Star.xml").unwrap()).unwrap();
    assert!(exact.contains("name=\"Star\""), "exact case must win");
    let folded = String::from_utf8(pkg.read("Library/Star.xml").unwrap()).unwrap();
    assert!(
        folded.contains("name=\"Star\""),
        "folded miss picks lexicographically smallest (LIBRARY/Star.xml)"
    );
}

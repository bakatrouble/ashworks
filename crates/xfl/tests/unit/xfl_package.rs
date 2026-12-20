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

#[test]
fn case_collision_parity_dir_and_zip_backends() {
    // Entries differing only by case at several components, as
    // BOTH a dir package and a zip. Both backends must choose
    // the same winner per request: exact case wins; on a
    // folded miss the lexicographically smallest full entry
    // name wins (LIBRARY/Glitter/Sparkle.xml < library/...).
    // Regression: per-component folder descent used to pick the
    // other tree for mixed-case requests (divergent winners).
    let root = scratch("case-parity");
    let content_a = STAR_XML.replace("name=\"Star\"", "name=\"SparkleA\"");
    let content_b = STAR_XML.replace("name=\"Star\"", "name=\"SparkleB\"");

    let dir_pkg = root.join("dir/Pkg.xfl");
    std::fs::create_dir_all(dir_pkg.join("LIBRARY/Glitter")).unwrap();
    std::fs::create_dir_all(dir_pkg.join("library/glitter")).unwrap();
    std::fs::write(dir_pkg.join("DOMDocument.xml"), SYMBOL_DOC).unwrap();
    std::fs::write(dir_pkg.join("LIBRARY/Glitter/Sparkle.xml"), &content_a).unwrap();
    std::fs::write(dir_pkg.join("library/glitter/sparkle.xml"), &content_b).unwrap();

    let zip_dir = root.join("zip");
    std::fs::create_dir_all(&zip_dir).unwrap();
    let written = write_zip(
        &zip_dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Glitter/Sparkle.xml", content_a.as_bytes()),
            ("library/glitter/sparkle.xml", content_b.as_bytes()),
        ],
    );
    let zip_pkg = zip_dir.join("Pkg.xfl");
    std::fs::rename(&written, &zip_pkg).unwrap();

    let dir = XflPackage::open(&dir_pkg).unwrap();
    let zip = XflPackage::open(&zip_pkg).unwrap();
    for (request, winner) in [
        ("LIBRARY/Glitter/Sparkle.xml", "SparkleA"),
        ("library/glitter/sparkle.xml", "SparkleB"),
        ("library/Glitter/Sparkle.xml", "SparkleA"),
        ("LIBRARY/glitter/sparkle.xml", "SparkleA"),
        ("LiBrArY/gLiTtEr/SpArKlE.xMl", "SparkleA"),
    ] {
        for (label, pkg) in [("dir", &dir), ("zip", &zip)] {
            let bytes = pkg.read(request).unwrap();
            let text = String::from_utf8(bytes).unwrap();
            assert!(
                text.contains(&format!("name=\"{winner}\"")),
                "{label} read({request}) must pick {winner}"
            );
            let parsed = pkg.parse_symbol(request).unwrap();
            assert_eq!(
                parsed.name.as_deref(),
                Some(winner),
                "{label} parse {request}"
            );
        }
    }
}

#[test]
fn windows_drive_and_absolute_zip_entries_resolve() {
    // Drive-prefixed (backslash and forward) and absolute entry
    // names normalize to package-relative form at ingestion, so
    // inventory, reads, and symbol resolution match the plain
    // folder package shape.
    for (scratch_name, doc_name, lib_name) in [
        (
            "drive-backslash",
            "C:\\DOMDocument.xml",
            "C:\\LIBRARY\\Star.xml",
        ),
        ("drive-forward", "C:/DOMDocument.xml", "C:/LIBRARY/Star.xml"),
        ("absolute", "/DOMDocument.xml", "/LIBRARY/Star.xml"),
    ] {
        let dir = scratch(scratch_name);
        let path = write_zip(
            &dir,
            &[
                (doc_name, SYMBOL_DOC.as_bytes()),
                (lib_name, STAR_XML.as_bytes()),
            ],
        );
        let pkg = XflPackage::open(&path).unwrap();
        let entries = pkg.entries().unwrap();
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(
            names.contains(&"DOMDocument.xml") && names.contains(&"LIBRARY/Star.xml"),
            "{scratch_name}: entries {names:?}"
        );
        let doc = pkg.parse_document().unwrap();
        let symbols = pkg.resolve_symbols(&doc).unwrap();
        assert_eq!(symbols.len(), 1, "{scratch_name}");
        assert_eq!(symbols[0].name.as_deref(), Some("Star"), "{scratch_name}");
    }
}

#[test]
fn repeated_zip_separators_normalize_to_canonical_key() {
    // ZIP edge case: `LIBRARY//Star.xml` resolves as the canonical
    // `LIBRARY/Star.xml`, matching folder-package reads; the raw
    // entry name never leaks into symbol resolution.
    let dir = scratch("double-slash-zip");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY//Star.xml", STAR_XML.as_bytes()),
        ],
    );
    let pkg = XflPackage::open(&path).unwrap();
    let names: Vec<String> = pkg.entries().unwrap().into_iter().map(|e| e.name).collect();
    assert!(names.contains(&"LIBRARY/Star.xml".to_string()), "{names:?}");
    assert_eq!(pkg.read("LIBRARY/Star.xml").unwrap(), STAR_XML.as_bytes());
    let doc = pkg.parse_document().unwrap();
    let symbols = pkg.resolve_symbols(&doc).unwrap();
    assert_eq!(symbols.len(), 1);
    assert_eq!(symbols[0].name.as_deref(), Some("Star"));
}

#[test]
fn zip_declared_size_cap_rejects_bomb_before_allocating() {
    // ZIP hardening: a central-directory entry declaring u32::MAX
    // uncompressed bytes used to be read_to_end'd eagerly. The
    // ingestion cap rejects it before allocating.
    let dir = scratch("zip-size-cap");
    let path = write_zip(
        &dir,
        &[
            ("DOMDocument.xml", SYMBOL_DOC.as_bytes()),
            ("LIBRARY/Star.xml", STAR_XML.as_bytes()),
        ],
    );
    let mut bytes = std::fs::read(&path).unwrap();
    let sig = b"PK\x01\x02";
    let mut patched = 0usize;
    for i in 0..bytes.len().saturating_sub(28) {
        if &bytes[i..i + 4] == sig {
            bytes[i + 24..i + 28].copy_from_slice(&u32::MAX.to_le_bytes());
            patched += 1;
        }
    }
    assert!(patched > 0, "fixture has no central-directory entries");
    std::fs::write(&path, &bytes).unwrap();
    let Err(err) = XflPackage::open(&path) else {
        panic!("oversized declared entry must be rejected")
    };
    assert!(
        err.to_string().contains("declares"),
        "expected declared-size cap error, got: {err}"
    );
}

#[test]
fn malformed_symbol_xml_surfaces_parse_error_not_masked_miss() {
    // Regression (robustness matrix V6b): a genuinely malformed
    // symbol file at the authored href must surface its XML
    // error from resolve_symbols, not be masked by the LIBRARY/
    // fallback's fabricated double-prefixed missing-entry error.
    let dir = scratch("malformed-symbol");
    std::fs::write(dir.join("DOMDocument.xml"), SYMBOL_DOC).unwrap();
    std::fs::create_dir_all(dir.join("LIBRARY")).unwrap();
    std::fs::write(
        dir.join("LIBRARY/Star.xml"),
        "<DOMSymbolItem name=\"Star\"><timeline><layers>",
    )
    .unwrap();
    let pkg = XflPackage::open(&dir).unwrap();
    let doc = pkg.parse_document().unwrap();
    let err = pkg
        .resolve_symbols(&doc)
        .expect_err("malformed symbol must error");
    assert!(
        matches!(err, flex_xfl::XflError::Xml { .. }),
        "expected Xml error at authored path, got: {err}"
    );
    assert!(
        !err.to_string().contains("LIBRARY/LIBRARY"),
        "error must not be masked by fallback miss: {err}"
    );
}

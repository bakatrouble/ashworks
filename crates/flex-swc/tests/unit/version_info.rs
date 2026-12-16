//! `VersionInfo.IsNewerLibVersion` (VersionInfo.java:187) +
//! `CatalogReader` cached `compareMajor=false` check
//! (CatalogReader.java:612): unknown catalog records are tolerated
//! only when the catalog lib version is newer than the compiler's
//! 1.2, comparing major *and* minor (as a Java `double`).

use std::cmp::Ordering;

use flex_swc::{
    compare_versions, is_newer_lib_version, is_newer_lib_version_with_compare_major,
    parse_catalog_xml,
};

fn catalog_with_unknown(version: &str) -> String {
    format!(
        "<swc><versions><swc version=\"{version}\" /></versions>\
         <libraries><library path=\"library.swf\">\
         <script name=\"a/B\" mod=\"1\"><def id=\"a:B\" /></script>\
         </library><frobnicate /></libraries></swc>"
    )
}

#[test]
fn unknown_in_libraries_tolerated_for_same_major_newer_minor() {
    // 1.3 > 1.2 in the full (compareMajor=false) comparison, even
    // though floor(1.3) == floor(1.2).
    assert!(parse_catalog_xml(&catalog_with_unknown("1.3")).is_ok());
}

#[test]
fn unknown_in_libraries_rejected_for_equal_or_older_versions() {
    for version in ["1.2", "1.1", "1.0"] {
        assert!(
            parse_catalog_xml(&catalog_with_unknown(version)).is_err(),
            "{version} must not tolerate unknown records"
        );
    }
}

#[test]
fn unknown_in_libraries_tolerated_for_newer_major() {
    assert!(parse_catalog_xml(&catalog_with_unknown("2.0")).is_ok());
}

#[test]
fn unknown_in_script_tolerated_only_when_full_version_newer() {
    let script_with_unknown = |version: &str| {
        format!(
            "<swc><versions><swc version=\"{version}\" /></versions>\
             <libraries><library path=\"library.swf\">\
             <script name=\"a/B\" mod=\"1\"><def id=\"a:B\" /><frobnicate /></script>\
             </library></libraries></swc>"
        )
    };
    assert!(parse_catalog_xml(&script_with_unknown("1.3")).is_ok());
    let err = parse_catalog_xml(&script_with_unknown("1.2")).expect_err("1.2 must reject");
    assert_eq!(
        err.to_string(),
        "unknown element frobnicate found in script section in catalog.xml."
    );
}

#[test]
fn unknown_record_before_any_version_is_rejected() {
    // CatalogReader.java:144 guards the null lib version before the
    // cached check, so an unknown record read before `<versions>`
    // throws even if a newer version is declared afterwards.
    let xml = "<swc><libraries><frobnicate /></libraries>\
        <versions><swc version=\"1.3\" /></versions></swc>";
    assert!(parse_catalog_xml(xml).is_err());
    let no_version = "<swc><libraries><frobnicate /></libraries></swc>";
    assert!(parse_catalog_xml(no_version).is_err());
}

#[test]
fn catalog_reader_caches_first_newer_verdict() {
    // CatalogReader.java:612-620 caches the first
    // IsNewerLibVersion(libVersion, false) result for the whole
    // reader: a later, older `<swc version>` must not un-tolerate
    // unknown records.
    let xml = "<swc><versions><swc version=\"1.3\" /></versions>\
        <libraries><frobnicate /></libraries>\
        <versions><swc version=\"1.0\" /></versions>\
        <libraries><frobnicate /></libraries></swc>";
    assert!(parse_catalog_xml(xml).is_ok());
}

#[test]
fn compare_major_true_floors_both_sides() {
    // Swc.java:507 path (`is_newer_lib_version`): major only.
    assert!(!is_newer_lib_version(Some("1.3")));
    assert!(!is_newer_lib_version_with_compare_major(Some("1.3"), true));
    assert!(is_newer_lib_version_with_compare_major(Some("2.0"), true));
    assert_eq!(compare_versions("1.3", "1.2", true), Ordering::Equal);
    assert_eq!(compare_versions("2.9", "1.2", true), Ordering::Greater);
    assert_eq!(compare_versions("0.9", "1.2", true), Ordering::Less);
}

#[test]
fn compare_major_false_compares_major_and_minor_as_double() {
    // CatalogReader.java:616 path: full double comparison.
    let newer = |v: &str| is_newer_lib_version_with_compare_major(Some(v), false);
    assert!(newer("1.3")); // equal major, newer minor
    assert!(newer("1.21")); // 1.21 > 1.2 as a double
    assert!(newer("2.0"));
    assert!(!newer("1.2")); // equal
    assert!(!newer("1.20")); // 1.20 == 1.2 as a double
    assert!(!newer("1.1")); // older minor
    assert!(!newer("1.10")); // 1.10 parses as 1.1 (VersionInfo.java:208)
    assert!(!newer("0.9")); // older major
    assert_eq!(compare_versions("1.3", "1.2", false), Ordering::Greater);
    assert_eq!(compare_versions("1.10", "1.2", false), Ordering::Less);
    assert_eq!(compare_versions("1.1", "1.2", false), Ordering::Less);
}

#[test]
fn malformed_versions_compare_as_zero_per_java() {
    // VersionInfo.java:213-235: NumberFormatException leaves v = 0.
    let newer = |v: Option<&str>| is_newer_lib_version_with_compare_major(v, false);
    assert!(!newer(None));
    assert!(!newer(Some("")));
    assert!(!newer(Some("bogus")));
    assert!(!newer(Some("1.2.3"))); // a.b.c is not a number
    assert!(!newer(Some("infinity"))); // Rust-only spelling; Java rejects
    assert_eq!(compare_versions("bogus", "0", false), Ordering::Equal);
    assert_eq!(compare_versions("", "0.0", false), Ordering::Equal);
    assert_eq!(compare_versions("bogus", "1.2", false), Ordering::Less);
}

#[test]
fn java_double_parse_accepts_trim_suffix_hex_and_specials() {
    let newer = |v: &str| is_newer_lib_version_with_compare_major(Some(v), false);
    assert!(newer(" 1.3 ")); // Double.parseDouble trims chars <= ' '
    assert!(newer("1.3d")); // float-type suffix
    assert!(newer("0x1.8p1")); // hex float = 3.0
    assert!(newer("Infinity"));
    // NaN != 1.2 and not < 1.2, so Java's fallthrough returns "greater"
    // (VersionInfo.java:243-252).
    assert!(newer("NaN"));
    assert_eq!(compare_versions("NaN", "1.2", false), Ordering::Greater);
}

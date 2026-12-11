//! Digest computation/verification and RSL wiring.

use flex_swc::digest::{
    check_rsl_digest, collect_rsl_links, is_dynamic_rsl, missing_rsl_url_msg, RslLinkEntry,
    DIGESTS_NOT_WRITTEN_MSG,
};
use flex_swc::types::{Digest, SwcCatalog, SwcLibrary};
use flex_swc::{
    compute_sha256_hex, create_digest_hash_value, is_signed_rsl_url, verify_library_digest,
    DigestVerdict, RslConfig, RslEntry,
};

#[test]
fn sha256_matches_known_vector() {
    // echo -n "abc" | sha256sum
    assert_eq!(
        compute_sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn digest_key_format_matches_java() {
    assert_eq!(create_digest_hash_value("SHA-256", false), "SHA-256false");
    assert_eq!(create_digest_hash_value("SHA-256", true), "SHA-256true");
}

#[test]
fn signed_url_detection() {
    assert!(is_signed_rsl_url("framework_4.16.1.swz"));
    assert!(!is_signed_rsl_url("framework_4.16.1.swf"));
    // Java is a plain endsWith check — query strings included.
    assert!(is_signed_rsl_url("framework_4.16.1.swf?x=.swz"));
}

#[test]
fn rsl_entry_parse_arg_pairs() {
    let args = [
        "libs/framework.swc",
        "framework.swf",
        "",
        "fail.swf",
        "fail.policy",
    ]
    .iter()
    .map(std::string::ToString::to_string)
    .collect::<Vec<_>>();
    let entry = RslEntry::parse_arg(&args).unwrap();
    assert_eq!(entry.swc_path, "libs/framework.swc");
    assert_eq!(entry.url_pairs.len(), 2);
    assert_eq!(
        entry.url_pairs[0],
        ("framework.swf".to_string(), String::new())
    );
    assert_eq!(
        entry.url_pairs[1],
        ("fail.swf".to_string(), "fail.policy".to_string())
    );
    // Too few args → None (caller reports MissingArgument).
    assert!(RslEntry::parse_arg(&["only.swc".to_string()]).is_none());
    // Empty rsl-url → None.
    assert!(RslEntry::parse_arg(&["a.swc".to_string(), String::new()]).is_none());
}

#[test]
fn static_link_empties_exclusions() {
    let mut cfg = RslConfig::new();
    let mut entry = RslEntry::new("libs/framework.swc");
    entry.add_pair("framework.swf", "");
    cfg.entries.push(entry);
    assert_eq!(cfg.excluded_swc_paths(), vec!["libs/framework.swc"]);
    assert!(cfg.is_rsl("libs/framework.swc"));
    cfg.static_link = true;
    assert!(cfg.excluded_swc_paths().is_empty());
    assert!(!cfg.is_rsl("libs/framework.swc"));
}

#[test]
fn verify_digest_roundtrip() {
    let bytes = b"fake library.swf bytes";
    let value = compute_sha256_hex(bytes);
    let mut catalog = SwcCatalog::default();
    catalog.libraries.insert(
        "library.swf".to_string(),
        SwcLibrary {
            path: "library.swf".to_string(),
            digests: vec![Digest {
                digest_type: Digest::SHA_256.to_string(),
                signed: false,
                value,
            }],
            ..Default::default()
        },
    );
    assert_eq!(
        verify_library_digest(&catalog, "library.swf", bytes, false),
        DigestVerdict::Match
    );
    assert_eq!(
        verify_library_digest(&catalog, "library.swf", b"other", false),
        DigestVerdict::Mismatch
    );
    assert_eq!(
        verify_library_digest(&catalog, "library.swf", bytes, true),
        DigestVerdict::Absent
    );
    assert_eq!(
        verify_library_digest(&catalog, "missing.swf", bytes, false),
        DigestVerdict::Absent
    );
}

#[test]
fn digestless_rsl_is_digests_not_written() {
    let empty = SwcCatalog::default();
    let err = check_rsl_digest(&empty, "library.swf", "libs/a.swc", false).unwrap_err();
    assert_eq!(err.message, DIGESTS_NOT_WRITTEN_MSG);
    assert_eq!(err.swc_path, "libs/a.swc");
    assert!(missing_rsl_url_msg().contains("'rsl-url'"));
    assert!(!is_dynamic_rsl(true));
    assert!(is_dynamic_rsl(false));
}

#[test]
fn rsl_links_join_signedness_to_digest_slot() {
    let mut entry = RslEntry::new("libs/framework.swc");
    entry.add_pair("framework.swf", "");
    entry.add_pair("framework.swz", "policy.xml");
    let mut catalog = SwcCatalog::default();
    catalog.libraries.insert(
        "library.swf".to_string(),
        SwcLibrary {
            path: "library.swf".to_string(),
            digests: vec![
                Digest {
                    digest_type: Digest::SHA_256.to_string(),
                    signed: false,
                    value: "unsigned-digest".to_string(),
                },
                Digest {
                    digest_type: Digest::SHA_256.to_string(),
                    signed: true,
                    value: "signed-digest".to_string(),
                },
            ],
            ..Default::default()
        },
    );
    let links = collect_rsl_links(&entry, Some(&catalog));
    assert_eq!(links.len(), 2);
    assert!(!links[0].signed);
    assert_eq!(links[0].digest.as_deref(), Some("unsigned-digest"));
    assert!(links[1].signed);
    assert_eq!(links[1].digest.as_deref(), Some("signed-digest"));
    assert!(links[1].describe().contains("signed=true"));
    // No catalog → digests absent (caller maps to DigestsNotWritten).
    let bare = collect_rsl_links(&entry, None);
    assert!(bare.iter().all(|link| link.digest.is_none()));
    // `RslLinkEntry` round-trips its fields.
    let first: &RslLinkEntry = &links[0];
    assert_eq!(first.swc_path, "libs/framework.swc");
}

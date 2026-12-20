//! `verify_rsl_entries` / `collect_all_rsl_links` (integration half).

use flex_swc::digest::{RslConfig, RslEntry, collect_all_rsl_links, verify_rsl_entries};
use flex_swc::types::{Digest, SwcCatalog, SwcLibrary};

fn catalog_with_both_slots() -> SwcCatalog {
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
    catalog
}

fn config_two_urls() -> RslConfig {
    let mut entry = RslEntry::new("libs/framework.swc");
    entry.add_pair("framework.swf", "");
    entry.add_pair("framework.swz", "");
    RslConfig {
        entries: vec![entry],
        static_link: false,
    }
}

#[test]
fn verify_passes_when_both_digest_slots_present() {
    let config = config_two_urls();
    let catalog = catalog_with_both_slots();
    assert!(verify_rsl_entries(&config.entries, Some(&catalog)).is_empty());
}

#[test]
fn verify_reports_digestless_swc_once() {
    let config = config_two_urls();
    let failures = verify_rsl_entries(&config.entries, None);
    // One failure per SWC (deduped across its URLs).
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].swc_path, "libs/framework.swc");
    assert!(failures[0].message.contains("2.0.1 compatibile SWC"));
}

#[test]
fn collect_all_links_empty_when_static() {
    let mut config = config_two_urls();
    config.static_link = true;
    let catalog = catalog_with_both_slots();
    assert!(collect_all_rsl_links(&config, Some(&catalog)).is_empty());
}

#[test]
fn collect_all_links_join_digests_per_url() {
    let config = config_two_urls();
    let catalog = catalog_with_both_slots();
    let links = collect_all_rsl_links(&config, Some(&catalog));
    assert_eq!(links.len(), 2);
    assert!(!links[0].signed);
    assert_eq!(links[0].digest.as_deref(), Some("unsigned-digest"));
    assert!(links[1].signed);
    assert_eq!(links[1].digest.as_deref(), Some("signed-digest"));
}

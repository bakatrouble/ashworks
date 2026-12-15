//! Java probe adaptations for the resid slice: `CatalogReader`
//! required-attribute/long helpers and digest signedness
//! (`CatalogReader.java:201-212,277,302,352-354,358,419-420,448-456,565-585`),
//! ASI extra-field block walking (`ExtraFieldUtils.java:90-117`,
//! `AsiExtraField.java:283-297`), `SwcCache` directory scan /
//! remove / lazy flag (`SwcCache.java:62-63,186-220,308-313`), and
//! empty-`SwcGroup` lookups (`SwcGroup.java` updateMaps).

use flex_swc::{CacheError, CatalogError, SwcCache, SwcGroup, parse_catalog_xml, validate_extra};

use super::support::{SAMPLE, fixture_swc};

fn catalog_with(body: &str) -> String {
    format!("<swc>{body}</swc>")
}

#[test]
fn catalog_required_attributes_missing_are_reference_shaped() {
    // Java `readAttribute(name, attrs, true)` throws
    // `SwcException.NoElementValue(name)` ("no value was found for
    // required element ${name}.") at the component className
    // (:277), library path (:302), script mod (:353) and file mod
    // (:420) sites. The Rust reader surfaces the same message via
    // `CatalogError::MissingAttr`.
    let cases: &[(&str, &str)] = &[
        (
            "<components><component name=\"Foo\" /></components>",
            "className",
        ),
        ("<libraries><library></library></libraries>", "path"),
        (
            "<libraries><library path=\"library.swf\">\
             <script name=\"a/B\" /></library></libraries>",
            "mod",
        ),
        ("<files><file path=\"docs/x.txt\" /></files>", "mod"),
    ];
    for (body, attr) in cases {
        let err = parse_catalog_xml(&catalog_with(body)).expect_err("required attribute must fail");
        assert_eq!(
            err,
            CatalogError::MissingAttr {
                element: err_element(&err),
                attr: (*attr).to_string(),
            },
            "{body}"
        );
        assert_eq!(
            err.to_string(),
            format!("no value was found for required element {attr}."),
            "{body}"
        );
    }
}

fn err_element(err: &CatalogError) -> String {
    match err {
        CatalogError::MissingAttr { element, .. } => element.clone(),
        other => panic!("expected MissingAttr, got {other:?}"),
    }
}

#[test]
fn catalog_bad_long_attribute_is_rejected() {
    // Java `readAttributeLong` (:575-585) delegates to
    // `new Long(str)`, surfacing a NumberFormatException for
    // non-numeric mod text. The Rust reader rejects the same input
    // as `CatalogError::BadInt` naming element/attr/value (the
    // message text itself is a Rust-side shape — recorded in
    // probe-adaptation.md).
    let xml = catalog_with(
        "<libraries><library path=\"library.swf\">\
         <script name=\"a/B\" mod=\"abc\" /></library></libraries>",
    );
    let err = parse_catalog_xml(&xml).expect_err("bad mod must fail");
    assert!(
        matches!(
            err,
            CatalogError::BadInt { ref element, ref attr, ref value }
                if element == "script" && attr == "mod" && value == "abc"
        ),
        "{err:?}"
    );
}

#[test]
fn catalog_digest_signed_flag_and_hash_key() {
    // Java DigestReader (:448-456): `signed` is optional (absent
    // means unsigned) and the map key is
    // `createDigestHashValue(type, signed)` (:596-602), which the
    // Rust `Digest::hash_key` mirrors.
    let xml = catalog_with(
        "<libraries><library path=\"library.swf\">\
         <digests>\
         <digest type=\"SHA-256\" signed=\"true\" value=\"aa\" />\
         <digest type=\"SHA-256\" value=\"bb\" />\
         </digests></library></libraries>",
    );
    let catalog = parse_catalog_xml(&xml).unwrap();
    let digests = &catalog.libraries["library.swf"].digests;
    assert_eq!(digests.len(), 2);
    assert!(digests[0].signed);
    assert_eq!(digests[0].hash_key(), "SHA-256true");
    assert!(!digests[1].signed);
    assert_eq!(digests[1].hash_key(), "SHA-256false");
}

fn asi_block(body: &[u8], crc_ok: bool) -> Vec<u8> {
    // One ASI block: LE header id + size, stored CRC (over `body`),
    // then the body bytes — the `AsiExtraField` local-data layout.
    let crc = if crc_ok {
        crc32fast::hash(body)
    } else {
        crc32fast::hash(body) ^ 1
    };
    let size = u16::try_from(4 + body.len()).unwrap();
    let mut raw = vec![0x6e_u8, 0x75];
    raw.extend_from_slice(&size.to_le_bytes());
    raw.extend_from_slice(&crc.to_le_bytes());
    raw.extend_from_slice(body);
    raw
}

#[test]
fn asi_unknown_blocks_are_skipped_and_empty_extra_passes() {
    // Java `ExtraFieldUtils.parse` (:90-117) walks header+length
    // blocks and instantiates `UnrecognizedExtraField` for unknown
    // ids (:73-86) without any CRC check; empty input parses to an
    // empty array. The Rust walk skips non-ASI blocks the same way.
    assert!(validate_extra(&[]).is_none());
    let mut unknown = vec![0x99_u8, 0x99, 0x03, 0x00, 1, 2, 3];
    unknown.extend_from_slice(&asi_block(&[9, 9, 9, 9], true));
    assert!(validate_extra(&unknown).is_none());
}

#[test]
fn asi_bad_crc_in_second_block_is_caught() {
    // `AsiExtraField.parseFromLocalFileData` (:283-297) verifies
    // each ASI block's stored CRC against the remaining bytes and
    // throws `BadCRC` on mismatch — including when a valid block
    // precedes it.
    let mut both = asi_block(&[1, 2, 3, 4], true);
    both.extend_from_slice(&asi_block(&[5, 6, 7, 8], false));
    let bad = validate_extra(&both).expect("second block CRC must be caught");
    assert_ne!(bad.given, bad.real);
    assert!(
        bad.to_string()
            .starts_with("bad CRC checksum in zip file of ")
    );
}

#[test]
fn cache_defaults_lazy_flag_and_missing_path() {
    // Java: `lazyRead` defaults true with a setter
    // (`SwcCache.java:71,308-310`), `CACHE_MAX_SIZE = 66` (:63) caps
    // the LRU, and `getSwcs` on a missing path throws
    // `SwcNotFound` (:186-191).
    let mut cache = SwcCache::new();
    assert!(cache.use_cache);
    assert!(cache.lazy_read);
    assert_eq!(cache.max_entries, Some(66));
    cache.set_lazy_read(false);
    assert!(!cache.lazy_read);

    let missing = std::env::temp_dir().join(format!(
        "flex_swc_resid_missing_{}_nope.swc",
        std::process::id()
    ));
    let err = cache
        .load_path(&missing)
        .expect_err("missing path must fail");
    assert!(
        matches!(err, CacheError::NotFound(ref p) if p == &missing.to_string_lossy().into_owned()),
        "{err:?}"
    );
}

#[test]
fn cache_dir_scan_skips_generated_and_non_swc() {
    // Java `getSwcs` directory arm (:212-220): one level only,
    // `*-generated.swc` never auto-read, non-SWC files ignored.
    let dir = std::env::temp_dir().join(format!("flex_swc_resid_scan_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let valid = fixture_swc(SAMPLE, false);
    std::fs::write(dir.join("a.swc"), &valid).unwrap();
    std::fs::write(dir.join("b-generated.swc"), &valid).unwrap();
    std::fs::write(dir.join("c.txt"), b"hi").unwrap();

    let mut cache = SwcCache::new();
    let loaded = cache.load_path(&dir).expect("dir scan loads");
    assert_eq!(loaded.len(), 1, "{loaded:?}");
    assert!(loaded[0].ends_with("a.swc"), "{loaded:?}");
    assert_eq!(cache.len(), 1);
    assert!(cache.get(&loaded[0]).is_some());

    // Java `SwcCache.remove(location)` (:310-313) drops the entry.
    assert!(cache.remove(&loaded[0]));
    assert!(!cache.remove(&loaded[0]));
    assert!(cache.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn empty_group_has_no_defs_and_missing_locations_are_skipped() {
    // Java probe: an empty-graph `SwcGroup` answers empty
    // maps/lists from every accessor and `getFile`/`getSwc` miss.
    // The Rust index answers the same empties; unknown cache
    // locations contribute nothing.
    let group = SwcGroup::default();
    assert_eq!(group.swc_count(), 0);
    assert_eq!(group.def_total(), 0);
    assert_eq!(group.script_count, 0);
    assert!(group.lookup_def("missing:Thing").is_none());
    assert_eq!(group.iter_defs().count(), 0);
    assert!(group.superseded().is_empty());

    let cache = SwcCache::new();
    let skipped = SwcGroup::from_cache(&cache, &["does-not-exist.swc".to_string()]);
    assert_eq!(skipped.swc_count(), 0);
    assert_eq!(skipped.def_total(), 0);
}

#[test]
fn group_lookup_accepts_colon_and_dot_forms() {
    // `SwcLibrary.getSymbol` (:130-143) rewrites `:` to `.` so both
    // spellings resolve; the Rust group index accepts both too.
    let (cache, low, high) = super::support::fixture_cache("residgroup");
    let group = SwcGroup::from_cache(&cache, &[low, high.clone()]);
    for form in ["a.B", "a:B"] {
        let owner = group.lookup_def(form).expect("both forms resolve");
        assert_eq!(owner.swc_location, high, "{form}");
        assert_eq!(owner.modtime, 200);
    }
    assert!(group.lookup_def("a:Missing").is_none());
}

//! Digest slot selection (`SwcLibrary.getDigest` keyed by
//! `CatalogReader.createDigestHashValue`, `CatalogReader.java:596-601`
//! + `SwcLibrary.java:313-320`): the signed and unsigned SHA-256
//! slots are distinct map entries, and verification only ever
//! consults the SHA-256 slot for its signedness.

use flex_swc::{DigestVerdict, compute_sha256_hex, parse_catalog_xml, verify_library_digest};

/// A library carrying both the signed and unsigned SHA-256 digests
/// keeps two slots keyed `SHA-256false` / `SHA-256true`; each
/// verification consults only its own slot.
#[test]
fn signed_and_unsigned_slots_verify_independently() {
    let bytes = b"library bytes";
    let value = compute_sha256_hex(bytes);
    let xml = format!(
        "<swc><libraries><library path=\"library.swf\">\
         <digests>\
         <digest type=\"SHA-256\" signed=\"false\" value=\"{value}\" />\
         <digest type=\"SHA-256\" signed=\"true\" value=\"signed-value\" />\
         </digests></library></libraries></swc>"
    );
    let catalog = parse_catalog_xml(&xml).expect("catalog parses");
    let lib = &catalog.libraries["library.swf"];
    assert_eq!(lib.digests.len(), 2);
    assert_eq!(lib.digests[0].hash_key(), "SHA-256false");
    assert_eq!(lib.digests[1].hash_key(), "SHA-256true");
    assert!(!lib.digests[0].signed);
    assert!(lib.digests[1].signed);

    assert_eq!(
        verify_library_digest(&catalog, "library.swf", bytes, false),
        DigestVerdict::Match
    );
    // The signed slot holds a different value, so the same bytes
    // mismatch there — slots are not interchangeable.
    assert_eq!(
        verify_library_digest(&catalog, "library.swf", bytes, true),
        DigestVerdict::Mismatch
    );
}

/// A recorded digest of another type is invisible to SHA-256
/// verification: `SwcLibrary.getDigest("SHA-256", …)` looks up the
/// `SHA-256…` key and finds nothing (`SwcLibrary.java:313-320`).
#[test]
fn non_sha256_recorded_digest_is_absent_for_sha256_verify() {
    let xml = "<swc><libraries><library path=\"library.swf\">\
        <digests><digest type=\"MD5\" signed=\"false\" value=\"abc\" />\
        </digests></library></libraries></swc>";
    let catalog = parse_catalog_xml(xml).expect("catalog parses");
    assert_eq!(catalog.libraries["library.swf"].digests.len(), 1);
    assert_eq!(
        verify_library_digest(&catalog, "library.swf", b"anything", false),
        DigestVerdict::Absent
    );
}

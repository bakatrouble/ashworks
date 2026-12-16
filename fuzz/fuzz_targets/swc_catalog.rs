#![no_main]
//! Fuzz SWC `catalog.xml` parsing (`flex_swc::parse_catalog_xml`) on
//! lossy text: malformed/deep catalogs must fail with typed
//! `CatalogError`s, never panic or recurse without bound (the reader is
//! an iterative event loop).

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    let text = String::from_utf8_lossy(data);
    let _ = flex_swc::parse_catalog_xml(&text);
    let _ = flex_swc::parse_catalog_xml_strict(&text);
});

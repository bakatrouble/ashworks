//! `catalog.xml` parsing: versions, features, scripts, strict mode,
//! 1.0 colon folding, 1.1 digest placement, numeric version ordering.

use flex_swc::{
    CatalogError, Digest, compare_lib_versions, parse_catalog_xml, parse_catalog_xml_strict,
};

use super::support::SAMPLE;

#[test]
fn parses_sample_catalog() {
    let catalog = parse_catalog_xml(SAMPLE).unwrap();
    assert_eq!(catalog.versions.lib_version.as_deref(), Some("1.2"));
    assert_eq!(catalog.versions.flex_version.as_deref(), Some("4.16.1"));
    assert!(catalog.features.script_deps);
    assert!(catalog.features.files);
    assert!(!catalog.features.debug);
    assert!(catalog.components.contains_key("mx.controls:Button"));
    assert_eq!(catalog.libraries["library.swf"].digests.len(), 1);
    assert_eq!(
        catalog.libraries["library.swf"].digests[0].digest_type,
        Digest::SHA_256
    );
    assert!(catalog.files.contains_key("docs/readme.txt"));
    assert_eq!(catalog.script_count(), 1);
    assert_eq!(catalog.def_count(), 1);
}

#[test]
fn parses_sample_script_details() {
    let catalog = parse_catalog_xml(SAMPLE).unwrap();
    let lib = &catalog.libraries["library.swf"];
    assert_eq!(lib.scripts.len(), 1);
    let script = &lib.scripts[0];
    assert_eq!(script.name, "mx/controls/Button");
    assert_eq!(script.modtime, 1_510_700_000_000);
    assert_eq!(script.signature_checksum, Some(42));
    assert_eq!(script.defs, vec!["mx.controls:Button"]);
    assert_eq!(script.deps.len(), 2);
    assert_eq!(lib.metadata, vec!["Bindable"]);
}

#[test]
fn rejects_script_without_name() {
    let bad = "<swc><libraries><library path=\"library.swf\">\
               <script mod=\"1\" /></library></libraries></swc>";
    assert!(matches!(
        parse_catalog_xml(bad),
        Err(CatalogError::MissingAttr { .. })
    ));
}

#[test]
fn unknown_features_recorded_lenient_rejected_strict() {
    let xml = "<swc><features><feature-method-deps required=\"true\" />\
               <feature-future /></features></swc>";
    let catalog = parse_catalog_xml(xml).unwrap();
    assert_eq!(catalog.unknown_features.len(), 2);
    assert!(
        catalog
            .unknown_features
            .iter()
            .any(|f| f.name == "feature-method-deps" && f.required)
    );
    assert!(
        catalog
            .unknown_features
            .iter()
            .any(|f| f.name == "feature-future" && !f.required)
    );
    assert!(matches!(
        parse_catalog_xml_strict(xml),
        Err(CatalogError::UnsupportedFeature(_))
    ));
    let optional = "<swc><features><feature-future /></features></swc>";
    assert!(parse_catalog_xml_strict(optional).is_ok());
}

#[test]
fn version_1_0_defs_fold_to_colon() {
    let xml = "<swc><versions><swc version=\"1.0\" /></versions>\
        <libraries><library path=\"library.swf\">\
        <script name=\"mx/controls/Button\" mod=\"1\">\
        <def id=\"mx.controls:Button\" /><def id=\"mx.controls.Button\" />\
        </script></library></libraries></swc>";
    let catalog = parse_catalog_xml(xml).unwrap();
    // Both spellings fold to one colon-form def.
    assert_eq!(
        catalog.libraries["library.swf"].scripts[0].defs,
        vec!["mx.controls:Button"]
    );
    // Pre-1.2 backfill: the big-5 metadata lands on the library.
    let meta = &catalog.libraries["library.swf"].metadata;
    for want in ["Bindable", "Managed", "ChangeEvent"] {
        assert!(meta.iter().any(|m| m == want), "missing {want}");
    }
}

#[test]
fn version_1_1_top_level_digests_attach_to_library_swf() {
    let xml = "<swc><versions><swc version=\"1.1\" /></versions>\
        <libraries><library path=\"library.swf\">\
        <script name=\"a/B\" mod=\"1\"><def id=\"a:B\" /></script>\
        </library></libraries>\
        <digests><digest type=\"SHA-256\" signed=\"false\" value=\"ff\" />\
        </digests></swc>";
    let catalog = parse_catalog_xml(xml).unwrap();
    assert_eq!(catalog.libraries["library.swf"].digests.len(), 1);
    assert_eq!(catalog.libraries["library.swf"].digests[0].value, "ff");
}

#[test]
fn version_compare_is_numeric() {
    // Java parses versions as `double` (VersionInfo.java:206-253), so
    // "1.10" is 1.1 and compares *less* than "1.2" — not dotted-numeric.
    assert_eq!(
        compare_lib_versions("1.10", "1.2"),
        std::cmp::Ordering::Less
    );
    assert_eq!(compare_lib_versions("1.0", "1.2"), std::cmp::Ordering::Less);
    assert_eq!(
        compare_lib_versions("1.2", "1.2"),
        std::cmp::Ordering::Equal
    );
}

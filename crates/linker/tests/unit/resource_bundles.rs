//! Resource-bundle report edge tests.
use ash_linker::resource_bundles::{
    is_resource_bundle_id, resource_bundle_id, resource_bundle_names,
};

/// Fixture builder: one metadata entry `(name, [(key, value)])` over a
/// string pool holding exactly `strings[1..]`.
fn abc_with_metadata(name: &str, items: &[(&str, &str)], strings: &[&str]) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(&[16, 0, 46, 0]); // minor 16, major 46
    buf.push(0); // ints: none
    buf.push(0); // uints: none
    buf.push(0); // doubles: none
    buf.push(u8::try_from(strings.len() + 1).expect("tiny fixture pool")); // strings: "" + pool
    for s in strings {
        buf.push(u8::try_from(s.len()).expect("tiny fixture string"));
        buf.extend_from_slice(s.as_bytes());
    }
    let idx = |s: &str| -> u8 {
        if s.is_empty() {
            return 0;
        }
        strings
            .iter()
            .position(|p| *p == s)
            .map_or(0, |i| u8::try_from(i + 1).expect("tiny fixture pool"))
    };
    buf.push(0); // namespaces: none
    buf.push(0); // namespace sets: none
    buf.push(0); // multinames: none
    buf.push(0); // methods: none
    buf.push(1); // metadata: one entry
    buf.push(idx(name)); // name
    buf.push(u8::try_from(items.len()).expect("tiny fixture")); // item count
    for (k, v) in items {
        buf.push(idx(k));
        buf.push(idx(v));
    }
    buf.push(0); // instances/classes: none
    buf.push(0); // scripts: none
    buf.push(0); // bodies: none
    buf
}

/// Minimal ABC carrying one `ResourceBundle("core")` metadata entry.
fn abc_with_resource_bundle() -> Vec<u8> {
    abc_with_metadata(
        "ResourceBundle",
        &[("", "core")],
        &["ResourceBundle", "core"],
    )
}

#[test]
fn decodes_resource_bundle_values() {
    // Sanity: the hand-built fixture must be a well-formed ABC first.
    ash_abc_core::UnifiedAbc::decode(&abc_with_resource_bundle()).expect("fixture ABC decodes");
    assert_eq!(
        resource_bundle_names(&abc_with_resource_bundle()),
        vec!["core"]
    );
}

#[test]
fn ignores_other_metadata_and_garbage() {
    // A non-RB metadata name yields nothing, even with values present.
    let buf = abc_with_metadata("Bindable", &[("", "xChanged")], &["Bindable", "xChanged"]);
    ash_abc_core::UnifiedAbc::decode(&buf).expect("variant fixture decodes");
    assert!(resource_bundle_names(&buf).is_empty());
    // Truncated / garbage input never panics, just yields nothing.
    assert!(resource_bundle_names(&[]).is_empty());
    assert!(resource_bundle_names(&[16, 0, 46]).is_empty());
    assert!(resource_bundle_names(&[0xff; 64]).is_empty());
}

#[test]
fn bundle_id_shape_round_trip() {
    assert_eq!(resource_bundle_id("en_US", "core"), "en_US$core_properties");
    assert!(is_resource_bundle_id("en_US$core_properties"));
    assert!(is_resource_bundle_id("ja_JP$skins_properties"));
    assert!(!is_resource_bundle_id("mx.core:UIComponent"));
    assert!(!is_resource_bundle_id("AS3"));
}

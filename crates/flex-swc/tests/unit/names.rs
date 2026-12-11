//! Qualified-name helpers: dot/colon conversion, packages, QNames.

use flex_swc::names::{normalize_def, package_of, split_qname, to_colon, to_dot};

#[test]
fn colon_dot_roundtrip() {
    assert_eq!(to_dot("mx.controls:Button"), "mx.controls.Button");
    assert_eq!(to_dot("mx.controls.Button"), "mx.controls.Button");
    assert_eq!(to_colon("mx.controls.Button"), "mx.controls:Button");
    // Idempotent on colon form.
    assert_eq!(to_colon("mx.controls:Button"), "mx.controls:Button");
    // Top-level names have no package separator.
    assert_eq!(to_colon("Button"), "Button");
    assert_eq!(package_of("mx.controls:Button"), "mx.controls");
    assert_eq!(package_of("Button"), "");
}

#[test]
fn qname_splits() {
    assert_eq!(split_qname("mx.controls:Button"), ("mx.controls", "Button"));
    assert_eq!(split_qname("mx.controls.Button"), ("mx.controls", "Button"));
    assert_eq!(split_qname("Button"), ("", "Button"));
    assert_eq!(normalize_def("mx.controls:Button"), "mx.controls.Button");
}

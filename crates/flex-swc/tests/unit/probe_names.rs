//! Utilconf naming-probe adaptations: `NameFormatter.toColon` /
//! `toDot` / `retrievePackageName` / `toQName` edges
//! (`NameFormatter.java:66-100,124-129,181-189`) mapped onto
//! `flex_swc::names`.
//!
//! Already covered in `names.rs` and not re-tested: plain
//! dot/colon round-trips, colon-form idempotence, bare-name
//! pass-through, and `split_qname` on ordinary dotted/colon forms.
//! The `__AS3__.vec.Vector` special arm of `toColon` (`:89-93`) has
//! no port equivalent — recorded in
//! `docs/workflow/probe-adaptation.md`, utilconf slice.

use flex_swc::names::{package_of, split_qname, to_colon, to_dot};

#[test]
fn to_colon_vector_and_dollar_forms_match_java() {
    // Probe arms: `toColon` falls through to the last-dot rule for
    // names that are neither `CLASS_VECTOR`- nor `VECTOR`-prefixed
    // (`:89-100`): the dot in `Vector.<String>` becomes the colon.
    assert_eq!(to_colon("Vector.<String>"), "Vector:<String>");
    // No dot at all (index -1): unchanged.
    assert_eq!(to_colon("Vector$String"), "Vector$String");
    // The `i > 0` guard (`:99`): a leading dot is not a separator.
    assert_eq!(to_colon(".C"), ".C");
}

#[test]
fn to_dot_replaces_every_colon_and_package_of_dot_form() {
    // `toDot(String)` (`:66-69`) converts all colons, and
    // `retrievePackageName` (`:124-129`) reads the package off the
    // dotted form — colon-form indexes map back onto the original.
    assert_eq!(to_dot("a:b.C"), "a.b.C");
    assert_eq!(package_of("mx.controls.Button"), "mx.controls");
    assert_eq!(package_of(".C"), "");
}

#[test]
fn split_qname_vector_form_splits_on_last_dot() {
    // `toQName` (`:181-189`) splits the dotted form at its last
    // dot: `Vector.<String>` is namespace `Vector`, local
    // `<String>` — the same pair `toColon` renders back above.
    assert_eq!(split_qname("Vector.<String>"), ("Vector", "<String>"));
}

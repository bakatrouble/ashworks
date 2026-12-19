//! `QName`/`PackageName`/`NsQualifiedName` tests.
//!
//! Ported assertions (S0): every case from
//! `flex-swc/tests/unit/names.rs` and `flex-swc/tests/unit/probe_names.rs`
//! (the `flex_swc::names` helpers deleted in step S0), the
//! `tocolon_matches_reference_fold` case from
//! `flex-config/tests/unit/compat.rs`, and the split semantics of
//! the three deleted `split_dotted` helpers. Java citations are to
//! `flex2/compiler/util/NameFormatter.java` in the SDK source tree.

use flex_ids::{NsQualifiedName, PackageName, QName, Symbol};

fn colon_of(text: &str) -> String {
    QName::parse_any(text).colon().to_string()
}

fn dotted_of(text: &str) -> String {
    QName::parse_any(text).dotted().to_string()
}

fn package_of(text: &str) -> String {
    QName::parse_any(text).package().as_str().to_string()
}

fn parts(qname: QName) -> (String, String) {
    (
        qname.package().as_str().to_string(),
        qname.local().as_str().to_string(),
    )
}

/// From `flex-swc/tests/unit/names.rs::colon_dot_roundtrip`
/// (`flex_swc::names::to_dot`/`to_colon`/`package_of`, deleted S0).
#[test]
fn colon_dot_roundtrip() {
    assert_eq!(dotted_of("mx.controls:Button"), "mx.controls.Button");
    assert_eq!(dotted_of("mx.controls.Button"), "mx.controls.Button");
    assert_eq!(colon_of("mx.controls.Button"), "mx.controls:Button");
    // Idempotent on colon form.
    assert_eq!(colon_of("mx.controls:Button"), "mx.controls:Button");
    // Top-level names have no package separator.
    assert_eq!(colon_of("Button"), "Button");
    assert_eq!(package_of("mx.controls:Button"), "mx.controls");
    assert_eq!(package_of("Button"), "");
}

/// From `flex-swc/tests/unit/names.rs::qname_splits`
/// (`split_qname`/`normalize_def`, deleted S0).
#[test]
fn qname_splits() {
    assert_eq!(
        parts(QName::parse_any("mx.controls:Button")),
        ("mx.controls".to_string(), "Button".to_string())
    );
    assert_eq!(
        parts(QName::parse_any("mx.controls.Button")),
        ("mx.controls".to_string(), "Button".to_string())
    );
    assert_eq!(
        parts(QName::parse_any("Button")),
        (String::new(), "Button".to_string())
    );
    assert_eq!(dotted_of("mx.controls:Button"), "mx.controls.Button");
}

/// From `flex-swc/tests/unit/probe_names.rs`:
/// `to_colon_vector_and_dollar_forms_match_java`
/// (`NameFormatter.java:89-100` fall-through arms).
#[test]
fn to_colon_vector_and_dollar_forms_match_java() {
    // Names neither `CLASS_VECTOR`- nor `VECTOR`-prefixed: the dot
    // in `Vector.<String>` becomes the colon.
    assert_eq!(colon_of("Vector.<String>"), "Vector:<String>");
    // No dot at all (index -1): unchanged.
    assert_eq!(colon_of("Vector$String"), "Vector$String");
    // The `i > 0` guard (`:107`): a leading dot is not a separator.
    assert_eq!(colon_of(".C"), ".C");
}

/// From `flex-swc/tests/unit/probe_names.rs`:
/// `to_dot_replaces_every_colon_and_package_of_dot_form`.
#[test]
fn to_dot_replaces_every_colon_and_package_of_dot_form() {
    // `toDot(String)` (`:66-69`) converts all colons.
    assert_eq!(dotted_of("a:b.C"), "a.b.C");
    assert_eq!(package_of("mx.controls.Button"), "mx.controls");
    assert_eq!(package_of(".C"), "");
}

/// From `flex-swc/tests/unit/probe_names.rs`:
/// `split_qname_vector_form_splits_on_last_dot`.
#[test]
fn split_qname_vector_form_splits_on_last_dot() {
    // `toQName` (`:181-187`) splits the dotted form at its last dot.
    assert_eq!(
        parts(QName::parse_dotted("Vector.<String>")),
        ("Vector".to_string(), "<String>".to_string())
    );
}

/// From `flex-config/tests/unit/compat.rs::tocolon_matches_reference_fold`
/// (`flex_config::compat::to_colon`, deleted S0).
#[test]
fn tocolon_matches_reference_fold() {
    assert_eq!(colon_of("com.example.One"), "com.example:One");
    assert_eq!(colon_of("mx.controls:Button"), "mx.controls:Button");
    assert_eq!(colon_of("TopLevel"), "TopLevel");
}

/// Java `toColon` vector arm (`NameFormatter.java:96-103`): the
/// `__AS3__.vec.Vector` prefix rewrites to `__AS3__.vec:Vector`
/// before the generic rule — the applied form is the case the
/// generic last-dot split gets wrong.
#[test]
fn vector_specialization_java_arm() {
    assert_eq!(
        parts(QName::parse_any("__AS3__.vec.Vector")),
        ("__AS3__.vec".to_string(), "Vector".to_string())
    );
    assert_eq!(
        colon_of("__AS3__.vec.Vector"),
        "__AS3__.vec:Vector",
        "dotted generic vector folds to the VECTOR colon form"
    );
    assert_eq!(
        colon_of("__AS3__.vec:Vector"),
        "__AS3__.vec:Vector",
        "already-colon vector is unchanged (idempotent)"
    );
    // `$`-suffixed specializations keep the suffix in the local part.
    assert_eq!(colon_of("__AS3__.vec.Vector$int"), "__AS3__.vec:Vector$int");
    assert_eq!(
        colon_of("__AS3__.vec:Vector$object"),
        "__AS3__.vec:Vector$object"
    );
    assert_eq!(
        dotted_of("__AS3__.vec:Vector$double"),
        "__AS3__.vec.Vector$double"
    );
    // Applied form: generic last-dot would give
    // `__AS3__.vec.Vector:<int>`; the Java arm gives the colon
    // after `Vector`.
    assert_eq!(
        parts(QName::parse_any("__AS3__.vec.Vector.<int>")),
        ("__AS3__.vec".to_string(), "Vector.<int>".to_string())
    );
    assert_eq!(
        colon_of("__AS3__.vec.Vector.<int>"),
        "__AS3__.vec:Vector.<int>"
    );
    assert_eq!(
        dotted_of("__AS3__.vec:Vector.<int>"),
        "__AS3__.vec.Vector.<int>"
    );
    assert!(QName::parse_any("__AS3__.vec.Vector$uint").is_vector());
    assert!(QName::vector().is_vector());
    assert!(!QName::parse_any("Vector.<int>").is_vector());
    assert!(!QName::parse_any("mx.controls.Button").is_vector());
}

/// The three deleted `split_dotted` helpers: `asc-semantics`
/// (Option-returning), `abc` emitter and `flex-compiler-core`
/// harvest (total). All split at the last dot; only the
/// no-separator case differs, modeled by `try_parse_dotted`.
#[test]
fn split_dotted_semantics() {
    assert_eq!(
        parts(QName::parse_dotted("a.b.C")),
        ("a.b".to_string(), "C".to_string())
    );
    // Total helpers: bare name -> ("", name).
    assert_eq!(
        parts(QName::parse_dotted("Foo")),
        (String::new(), "Foo".to_string())
    );
    // Leading dot splits at index 0 in the dotted parser (toQName).
    assert_eq!(
        parts(QName::parse_dotted(".C")),
        (String::new(), "C".to_string())
    );
    // Option helper: None iff no separator.
    assert_eq!(QName::try_parse_dotted("Foo"), None);
    assert_eq!(
        QName::try_parse_dotted("a.b.C").map(parts),
        Some(("a.b".to_string(), "C".to_string()))
    );
    assert_eq!(
        QName::try_parse_dotted(".C").map(parts),
        Some((String::new(), "C".to_string()))
    );
}

/// `parse_colon` splits at the last colon; vector forms parse in
/// either spelling from every entry point.
#[test]
fn parse_colon_and_entry_points_agree() {
    assert_eq!(
        parts(QName::parse_colon("a.b:C")),
        ("a.b".to_string(), "C".to_string())
    );
    assert_eq!(
        QName::parse_colon("__AS3__.vec.Vector$int"),
        QName::parse_any("__AS3__.vec:Vector$int")
    );
    assert_eq!(
        QName::parse_dotted("mx.controls:Button"),
        QName::parse_any("mx.controls.Button")
    );
}

/// Package prefix checks are segment-aware.
#[test]
fn package_prefix_checks() {
    let controls = PackageName::intern("mx.controls");
    assert!(controls.starts_with_package_prefix(&PackageName::intern("mx")));
    assert!(controls.starts_with_package_prefix(&controls));
    assert!(controls.starts_with_package_prefix(&PackageName::unnamed()));
    assert!(!controls.starts_with_package_prefix(&PackageName::intern("mx.controls.Button")));
    assert!(
        !PackageName::intern("mxcontrols").starts_with_package_prefix(&PackageName::intern("mx"))
    );
    assert!(!PackageName::unnamed().starts_with_package_prefix(&PackageName::intern("mx")));
    // String variant tolerates the mixed `EXTERNAL_PREFIXES` spellings.
    assert!(controls.starts_with_package_str("mx."));
    assert!(controls.starts_with_package_str("mx:"));
    assert!(controls.starts_with_package_str("mx"));

    let button = QName::parse_any("mx.controls.Button");
    assert!(button.is_in_package(&controls));
    assert!(button.starts_with_package_prefix(&PackageName::intern("mx")));
    assert!(!button.is_in_package(&PackageName::intern("mx")));
    assert_eq!(
        PackageName::intern("mx.controls")
            .segments()
            .collect::<Vec<_>>(),
        vec!["mx", "controls"]
    );
    assert_eq!(PackageName::unnamed().segments().count(), 0);
}

/// Java `normalizePackageName` (`NameFormatter.java:133-136`).
#[test]
fn normalize_package_name_strips_internal() {
    assert_eq!(
        PackageName::intern("mx.core$internal")
            .without_internal_suffix()
            .as_str(),
        "mx.core"
    );
    assert_eq!(
        PackageName::intern("mx.core")
            .without_internal_suffix()
            .as_str(),
        "mx.core"
    );
    assert_eq!(
        PackageName::intern("$internal")
            .without_internal_suffix()
            .as_str(),
        ""
    );
}

/// `ns::name` is not a package QName: `parse_any` keeps it whole
/// as a bare local (the pre-S0 string helpers' behavior), and
/// `NsQualifiedName` is the explicit typed split.
#[test]
fn ns_qualified_forms() {
    assert_eq!(
        parts(QName::parse_any("ns::name")),
        (String::new(), "ns::name".to_string())
    );
    assert_eq!(colon_of("ns::name"), "ns::name");
    assert_eq!(colon_of("CONFIG::N"), "CONFIG::N");

    let qualified = NsQualifiedName::parse("ns::name").unwrap();
    assert_eq!(qualified.qualifier, Symbol::intern("ns"));
    assert_eq!(qualified.name, Symbol::intern("name"));
    assert_eq!(qualified.to_string(), "ns::name");

    let literal = NsQualifiedName::parse("\"uri\"::name").unwrap();
    assert_eq!(literal.qualifier.as_str(), "\"uri\"");
    assert_eq!(literal.to_string(), "\"uri\"::name");

    assert_eq!(NsQualifiedName::parse("plain"), None);
    assert_eq!(NsQualifiedName::parse("::name"), None);
    assert_eq!(NsQualifiedName::parse("ns::"), None);
}

/// Display identity: `QName` prints dotted; accessors return the
/// interned parts.
#[test]
fn display_and_accessors() {
    let qname = QName::from_parts("mx.controls", "Button");
    assert_eq!(qname.to_string(), "mx.controls.Button");
    assert_eq!(qname.dotted().to_string(), "mx.controls.Button");
    assert_eq!(qname.colon().to_string(), "mx.controls:Button");
    assert_eq!(qname.package, PackageName::intern("mx.controls"));
    assert_eq!(qname.local(), Symbol::intern("Button"));
    assert_eq!(
        format!("{qname:?}"),
        "QName { package: \"mx.controls\", name: \"Button\" }"
    );
}

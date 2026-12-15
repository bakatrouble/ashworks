//! Package-form namespace components (`xmlns:f="fxg.views.*"`) in codegen
//! (public API only).
//!
//! A `<f:x0/>` tag under a package-form URI names the class
//! `fxg.views.x0` (an `.fxg` view or a sibling unit the driver stages), so
//! the document must generate. Real manifest URIs that the built-in table
//! does not map must keep the `cannot resolve component type` rejection.

use flex_mxml::r#gen::{GenError, PackageClassCheck};
use flex_mxml::{GenOptions, generate, parse};

/// Check that provides exactly `fxg.views.x0` (what a staged `.fxg` gives).
fn provides_x0() -> PackageClassCheck {
    PackageClassCheck::new(|class: &str| class == "fxg.views.x0")
}

#[test]
fn package_form_view_tag_generates_its_class() {
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:f=\"fxg.views.*\"><f:x0/></s:Application>",
    )
    .unwrap();
    let opts = GenOptions::new("", "PkgForm").with_package_classes(provides_x0());
    let code = generate(&doc, &opts)
        .unwrap_or_else(|err| panic!("package-form view must generate: {err}"))
        .code;
    assert!(
        code.contains("fxg.views.x0"),
        "view tag must reference its package class:\n{code}"
    );
}

#[test]
fn package_form_view_without_source_is_rejected() {
    // Without a resolvability check the single-document gen cannot see the
    // file: the reference's `cannot resolve component type` stays.
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:f=\"fxg.views.*\"><f:x0/></s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "PkgForm")).unwrap_err();
    assert!(
        matches!(err, GenError::UnresolvedType { ref qualified } if qualified == "f:x0"),
        "expected UnresolvedType for f:x0, got {err}"
    );
}

#[test]
fn package_form_view_not_on_source_path_is_rejected() {
    // The check answers per class: `bg01` is not provided, so it stays
    // unresolvable (the blessed `Could not resolve <local:bg01>` shape).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:f=\"fxg.views.*\"><f:bg01/></s:Application>",
    )
    .unwrap();
    let opts = GenOptions::new("", "PkgForm").with_package_classes(provides_x0());
    assert!(generate(&doc, &opts).is_err());
}

#[test]
fn bare_star_root_resolves_via_check() {
    // Root base in the bare `*` namespace (the empty package): the
    // sibling superclass names itself `Base` and imports verbatim
    // (`NameMappings.java:81-101`; `DocumentInfo.java:159-165`).
    let doc = parse(
        "<local:Base xmlns:local=\"*\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\"><s:Label text=\"hi\"/></local:Base>",
    )
    .unwrap();
    let opts = GenOptions::new("", "Main")
        .with_package_classes(PackageClassCheck::new(|class: &str| class == "Base"));
    let code = generate(&doc, &opts)
        .unwrap_or_else(|err| panic!("bare-star root must generate: {err}"))
        .code;
    assert!(
        code.contains("extends Base"),
        "root extends the sibling:\n{code}"
    );
    assert!(
        code.contains("import Base;"),
        "superclass import verbatim:\n{code}"
    );
}

#[test]
fn bare_star_root_without_check_is_base_class_not_found() {
    // A single-document gen cannot prove the sibling exists: the
    // reference `BaseClassNotFound` rejection stays
    // (`InterfaceCompiler.java:295-301`).
    let doc = parse(
        "<local:Base xmlns:local=\"*\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\"><s:Label text=\"hi\"/></local:Base>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "Main")).unwrap_err();
    assert!(
        matches!(err, GenError::BaseClassNotFound { ref base_class_name, .. } if base_class_name == "Base"),
        "expected BaseClassNotFound for Base, got {err}"
    );
}

#[test]
fn bare_star_child_resolves_via_check() {
    // Same-package sibling child tag under `*`: resolves to the
    // bare class name when the source-path probe provides it.
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:local=\"*\"><local:Helper/></s:Application>",
    )
    .unwrap();
    let opts = GenOptions::new("", "Main")
        .with_package_classes(PackageClassCheck::new(|class: &str| class == "Helper"));
    let code = generate(&doc, &opts)
        .unwrap_or_else(|err| panic!("bare-star child must generate: {err}"))
        .code;
    assert!(
        code.contains("Helper"),
        "child references its class:\n{code}"
    );
}

#[test]
fn unmapped_manifest_uri_still_unresolved() {
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:m=\"library://example.com/manifest\"><m:Widget/></s:Application>",
    )
    .unwrap();
    let err = generate(&doc, &GenOptions::new("", "Unmapped")).unwrap_err();
    assert!(
        matches!(err, GenError::UnresolvedType { ref qualified } if qualified == "m:Widget"),
        "expected UnresolvedType for m:Widget, got {err}"
    );
}

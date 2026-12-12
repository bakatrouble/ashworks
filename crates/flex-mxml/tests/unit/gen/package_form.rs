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

//! Packaged documents name their watcher-setup companion with the
//! package prefix (`MxmlDocument.getWatcherSetupUtilClassName`,
//! `MxmlDocument.java:987-1003`): `_<Package_>ClassWatcherSetupUtil`
//! with package dots as underscores, emitted into the generated
//! initializer by `ImplementationGenerator.java:3095-3105`. The
//! default package keeps the bare `_ClassWatcherSetupUtil` shape.

use flex_mxml::{GenOptions, generate, parse};

const PACKAGED_DOC: &str = r#"<s:VGroup xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
    <fx:Script><![CDATA[
        [Bindable]
        public var title:String = "x";
    ]]></fx:Script>
    <s:Label id="lab" text="{title}"/>
</s:VGroup>"#;

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: fixtures are known-valid"
)]
fn generate_packaged(package: &str, class: &str) -> flex_mxml::r#gen::Generated {
    let doc = parse(PACKAGED_DOC).expect("packaged fixture parses");
    generate(&doc, &GenOptions::new(package, class)).expect("packaged fixture generates")
}

#[test]
fn packaged_document_names_watcher_with_package_prefix() {
    let generated = generate_packaged("comps", "Comp");
    assert!(generated.has_bindings, "binding present");
    assert!(
        generated
            .code
            .contains("getDefinitionByName(\"_comps_CompWatcherSetupUtil\")"),
        "packaged watcher name in initializer:\n{}",
        generated.code
    );
    assert!(
        !generated
            .code
            .contains("getDefinitionByName(\"_CompWatcherSetupUtil\")"),
        "unqualified watcher name must not appear:\n{}",
        generated.code
    );
}

#[test]
fn deep_package_flattens_every_dot() {
    let generated = generate_packaged("x.y", "Deep");
    assert!(
        generated
            .code
            .contains("getDefinitionByName(\"_x_y_DeepWatcherSetupUtil\")"),
        "deep package watcher name:\n{}",
        generated.code
    );
}

#[test]
fn default_package_watcher_name_unchanged() {
    let generated = generate_packaged("", "Comp");
    assert!(
        generated
            .code
            .contains("getDefinitionByName(\"_CompWatcherSetupUtil\")"),
        "default-package watcher name unchanged:\n{}",
        generated.code
    );
}

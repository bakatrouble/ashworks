//! `CatalogWriter` write/read round-trips (`CatalogWriter.java`,
//! `CatalogReader.java`): optional attributes are omitted when unset,
//! the components feature follows the component list, and a rendered
//! catalog parses back to the same scripts, metadata, files and
//! digests the reference `Swc.save`/`Swc.read` pair exchanges.

use flex_swc::parse_catalog_xml;
use flex_swc::types::dep_type;
use flex_swc::write::{CatalogComponent, CatalogFile, CatalogInput, CatalogScript, render};

fn script() -> CatalogScript {
    CatalogScript {
        name: "p/First".into(),
        modtime: 123,
        signature_checksum: None,
        defs: vec!["p:First".into()],
        deps: vec![
            ("base:Type".into(), dep_type::INHERITANCE.into()),
            ("p:Other".into(), dep_type::SIGNATURE.into()),
        ],
    }
}

/// Java `CatalogWriter.writeAttribute` (`CatalogWriter.java:308-324`):
/// a null optional value writes nothing, while required values always
/// render. The Rust writer mirrors this for the optional component
/// `name`/`uri` attributes and the optional `signatureChecksum`.
#[test]
fn optional_attributes_are_omitted_when_unset() {
    let bare = [CatalogComponent {
        class_name: "p:Bare".into(),
        name: None,
        uri: None,
    }];
    let text = render(&CatalogInput {
        scripts: &[script()],
        components: &bare,
        files: &[],
        metadata: &[],
        digest: "aa",
    });
    assert!(
        text.contains("<component className=\"p:Bare\"  />"),
        "{text}"
    );
    assert!(!text.contains("signatureChecksum"), "{text}");

    let full = [CatalogComponent {
        class_name: "p:C".into(),
        name: Some("C".into()),
        uri: Some("uri:test".into()),
    }];
    let mut signed = script();
    signed.signature_checksum = Some(456);
    let text = render(&CatalogInput {
        scripts: &[signed],
        components: &full,
        files: &[],
        metadata: &[],
        digest: "aa",
    });
    assert!(
        text.contains("<component className=\"p:C\" name=\"C\" uri=\"uri:test\"  />"),
        "{text}"
    );
    assert!(text.contains("signatureChecksum=\"456\""), "{text}");
}

/// Java `CatalogWriter.writeFeature` (`CatalogWriter.java:134-140`)
/// emits a feature element only when enabled, and `Swc.save`
/// (`Swc.java:400-403`) enables `feature-components` exactly when the
/// component collection is non-empty. The Rust renderer encodes the
/// same coupling: no components, no feature element.
#[test]
fn components_feature_follows_nonempty_component_list() {
    let empty = render(&CatalogInput {
        scripts: &[script()],
        components: &[],
        files: &[],
        metadata: &[],
        digest: "aa",
    });
    assert!(!empty.contains("feature-components"), "{empty}");
    assert!(!empty.contains("<components>"), "{empty}");

    let one = [CatalogComponent {
        class_name: "p:C".into(),
        name: Some("C".into()),
        uri: Some("uri:test".into()),
    }];
    let full = render(&CatalogInput {
        scripts: &[script()],
        components: &one,
        files: &[],
        metadata: &[],
        digest: "aa",
    });
    assert!(full.contains("    <feature-components />\n"), "{full}");
    assert!(full.contains("  <components>\n"), "{full}");
}

/// A catalog rendered by the writer parses back through the reader
/// with versions, script defs/deps, metadata, file modtimes and the
/// digest intact — the `Swc.save` → `Swc.read` round trip
/// (`Swc.java:396-443`, `CatalogReader`).
#[test]
#[allow(
    clippy::cognitive_complexity,
    reason = "flat assertion sequence over one parsed catalog"
)]
fn rendered_catalog_round_trips_through_reader() {
    let components = [CatalogComponent {
        class_name: "p:C".into(),
        name: Some("C".into()),
        uri: Some("uri:test".into()),
    }];
    let files = [CatalogFile {
        path: "assets/data.txt".into(),
        modtime: 3,
    }];
    let text = render(&CatalogInput {
        scripts: &[script()],
        components: &components,
        files: &files,
        metadata: &["Bindable".into(), "SkinPart".into()],
        digest: "cafebabe",
    });
    let catalog = parse_catalog_xml(&text).expect("rendered catalog parses");
    assert_eq!(catalog.versions.lib_version.as_deref(), Some("1.2"));
    assert_eq!(catalog.versions.flex_version.as_deref(), Some("4.16.1"));
    assert_eq!(catalog.versions.flex_build.as_deref(), Some("20171115"));
    assert_eq!(catalog.versions.minimum_version.as_deref(), Some("3.0.0"));
    let component = &catalog.components["p:C"];
    assert_eq!(component.name.as_deref(), Some("C"));
    assert_eq!(component.uri.as_deref(), Some("uri:test"));

    let lib = &catalog.libraries["library.swf"];
    assert_eq!(lib.scripts.len(), 1);
    assert_eq!(lib.scripts[0].name, "p/First");
    assert_eq!(lib.scripts[0].modtime, 123);
    assert_eq!(lib.scripts[0].defs, vec!["p:First"]);
    assert_eq!(
        lib.scripts[0]
            .deps
            .iter()
            .map(|d| (d.id.as_str(), d.dep_type.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            ("base:Type", Some(dep_type::INHERITANCE)),
            ("p:Other", Some(dep_type::SIGNATURE)),
        ]
    );
    assert_eq!(lib.metadata, vec!["Bindable", "SkinPart"]);
    assert_eq!(lib.digests.len(), 1);
    assert_eq!(lib.digests[0].digest_type, "SHA-256");
    assert!(!lib.digests[0].signed);
    assert_eq!(lib.digests[0].value, "cafebabe");
    assert_eq!(catalog.files["assets/data.txt"].path, "assets/data.txt");
    assert_eq!(catalog.files["assets/data.txt"].modtime, 3);
}

/// Java `Swc.addComponent` (`Swc.java:643-646`) and the reader's
/// component map (`CatalogReader.java:284`) key components by class
/// name, so a second component with the same class name replaces the
/// first rather than adding a duplicate entry.
#[test]
fn duplicate_component_class_name_last_one_wins() {
    let xml = "<swc><components>\
        <component className=\"p:C\" name=\"First\" uri=\"uri:first\" />\
        <component className=\"p:C\" name=\"Second\" uri=\"uri:second\" />\
        </components></swc>";
    let catalog = parse_catalog_xml(xml).expect("catalog parses");
    assert_eq!(catalog.components.len(), 1);
    let component = &catalog.components["p:C"];
    assert_eq!(component.name.as_deref(), Some("Second"));
    assert_eq!(component.uri.as_deref(), Some("uri:second"));
}

/// `<ext>` externs (`CatalogReader.java:381`) and untyped `<dep>`
/// records parse with their text/type preserved: a dep without a
/// `type` attribute keeps `dep_type == None` (Java
/// `SwcDependency.getType()` null), typed deps keep their code.
#[test]
fn externs_and_untyped_deps_parse_verbatim() {
    let xml = "<swc><libraries><library path=\"library.swf\">\
        <script name=\"p/First\" mod=\"1\">\
        <dep id=\"base:Type\" /><dep id=\"ns:Thing\" type=\"n\" />\
        </script><ext>ext.Type</ext></library></libraries></swc>";
    let catalog = parse_catalog_xml(xml).expect("catalog parses");
    let lib = &catalog.libraries["library.swf"];
    assert_eq!(lib.externs, vec!["ext.Type"]);
    let deps = &lib.scripts[0].deps;
    assert_eq!(deps.len(), 2);
    assert_eq!(deps[0].id, "base:Type");
    assert_eq!(deps[0].dep_type, None);
    assert_eq!(deps[1].dep_type.as_deref(), Some(dep_type::NAMESPACE));
}

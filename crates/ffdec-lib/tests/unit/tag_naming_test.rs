// SPDX-License-Identifier: LGPL-3.0-or-later
//! RemoveTag `exp` + ImportAssets `imp` naming
//! segments (FLEX-218 tags2 slice 3; Java
//! `RemoveTag.java:44-73`,
//! `ImportAssetsTag.java:139-152`,
//! `Helper.escapeExportname` Helper.java:251-256).

use ffdec_lib::flash::tags::base::remove_tag::escape_exportname;
use ffdec_lib::flash::tags::import_assets_tag::ImportAssetsTag;
use ffdec_lib::flash::tags::import_assets2_tag::ImportAssets2Tag;
use ffdec_lib::flash::tags::remove_object_tag::RemoveObjectTag;
use ffdec_lib::flash::tags::remove_object2_tag::RemoveObject2Tag;
use ffdec_lib::flash::tags::tag::Tag;
use ffdec_lib::flash::tags::tag_stub::TagStub;
use ffdec_lib::flash::tags::tag_type_info::{KNOWN_TAG_CLASS_ROWS, known_tag_class_name};

#[test]
fn remove_object_exp_segment() {
    let mut tag = RemoveObjectTag::new();
    tag.character_id = 42;
    tag.depth = 3;

    // No export context: chid/dpt only.
    let props = tag.get_name_properties();
    assert_eq!(props.get("chid").map(String::as_str), Some("42"));
    assert_eq!(props.get("dpt").map(String::as_str), Some("3"));
    assert!(!props.contains_key("exp"));
    assert_eq!(tag.get_export_file_name(), "RemoveObject_42_3");

    // With export context (SWF.getExportName result).
    let props = tag.get_name_properties_with_export(Some("myExport"));
    assert_eq!(props.get("exp").map(String::as_str), Some("\"myExport\""));
    assert_eq!(props.get("chid").map(String::as_str), Some("42"));
    assert_eq!(props.get("dpt").map(String::as_str), Some("3"));
    assert_eq!(
        tag.get_export_file_name_with_export(Some("myExport")),
        "RemoveObject_42_myExport_3"
    );
    assert_eq!(
        tag.get_export_file_name_with_export(None),
        "RemoveObject_42_3"
    );
}

#[test]
fn remove_object2_exp_segment() {
    let mut tag = RemoveObject2Tag::new();
    tag.depth = 7;
    let props = tag.get_name_properties_with_export(Some("exp2"));
    assert!(!props.contains_key("chid"));
    assert_eq!(props.get("exp").map(String::as_str), Some("\"exp2\""));
    assert_eq!(props.get("dpt").map(String::as_str), Some("7"));
    assert_eq!(
        tag.get_export_file_name_with_export(Some("exp2")),
        "RemoveObject2_exp2_7"
    );
    assert_eq!(tag.get_export_file_name(), "RemoveObject2_7");
}

#[test]
fn escape_exportname_forms() {
    assert_eq!(escape_exportname("plain", true), "\"plain\"");
    assert_eq!(escape_exportname("plain", false), "plain");
    assert_eq!(
        escape_exportname("__Packages.com.example.Foo", true),
        "__Packages.com.example.Foo"
    );
}

#[test]
fn import_assets_single_asset_imp() {
    let mut tag = ImportAssetsTag::new();
    tag.tags = vec![9];
    tag.names = vec!["assetOne".to_string()];
    let props = tag.get_name_properties();
    assert_eq!(props.get("chid").map(String::as_str), Some("9"));
    assert_eq!(props.get("imp").map(String::as_str), Some("\"assetOne\""));

    // Multi-asset: no chid/imp (Java size==1 gate).
    tag.tags = vec![9, 10];
    tag.names = vec!["a".to_string(), "b".to_string()];
    let props = tag.get_name_properties();
    assert!(!props.contains_key("chid"));
    assert!(!props.contains_key("imp"));

    // __Packages arm prints the dotted chain.
    let mut tag2 = ImportAssets2Tag::new();
    tag2.tags = vec![11];
    tag2.names = vec!["__Packages.com.example.Bar".to_string()];
    let props = tag2.get_name_properties();
    assert_eq!(props.get("chid").map(String::as_str), Some("11"));
    assert_eq!(
        props.get("imp").map(String::as_str),
        Some("__Packages.com.example.Bar")
    );
}

/// Known-class registry + TagStub `tcl` segment
/// (FLEX-218 tags2 slice 4; Java
/// `Tag.getKnownClasses` Tag.java:322-441,
/// `TagStub.getNameProperties` TagStub.java:81-96).
#[test]
fn known_tag_classes_and_stub_tcl() {
    assert_eq!(KNOWN_TAG_CLASS_ROWS.len(), 90);
    assert_eq!(Tag::get_known_classes().len(), 90);
    assert_eq!(
        Tag::get_known_class_by_name("DefineBinaryData").map(|i| i.id),
        Some(87)
    );
    assert!(Tag::get_known_class_by_name("NoSuchTag").is_none());

    // Shared id 41 splits by version (the only
    // duplicate in the Java registry).
    assert_eq!(
        known_tag_class_name(41, 6),
        Some("SerialNumber"),
        "v6 selects SerialNumber"
    );
    assert_eq!(
        known_tag_class_name(41, 7),
        Some("ProductInfo"),
        "v7 selects ProductInfo"
    );
    assert_eq!(Tag::get_known_tag_class_name(41, 7), Some("ProductInfo"));
    // Single-candidate ids resolve at any version.
    assert_eq!(known_tag_class_name(72, 3), Some("DoABC"));
    assert_eq!(known_tag_class_name(0, 10), Some("End"));
    assert_eq!(known_tag_class_name(9999, 10), None);
}

#[test]
fn tag_stub_tcl_name_properties() {
    // TagStub name properties carry tcl + tid.
    let stub = TagStub::new(Tag::new(41, "Tag41", None), 0, 0);
    let props = stub.get_name_properties_with_version(7);
    assert_eq!(props.get("tcl").map(String::as_str), Some("ProductInfo"));
    assert_eq!(props.get("tid").map(String::as_str), Some("41"));
    let props = stub.get_name_properties_with_version(6);
    assert_eq!(props.get("tcl").map(String::as_str), Some("SerialNumber"));

    let unknown = TagStub::new(Tag::new(9999, "Tag9999", None), 0, 0);
    let props = unknown.get_name_properties_with_version(10);
    assert!(!props.contains_key("tcl"));
    assert_eq!(props.get("tid").map(String::as_str), Some("9999"));
    // Version-less form keeps tid only.
    let props = stub.get_name_properties();
    assert!(!props.contains_key("tcl"));
    assert_eq!(props.get("tid").map(String::as_str), Some("41"));
}

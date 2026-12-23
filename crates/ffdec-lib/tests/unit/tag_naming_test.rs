// SPDX-License-Identifier: LGPL-3.0-or-later
//! RemoveTag `exp` + ImportAssets `imp` naming
//! segments (tags2; Java
//! `RemoveTag.java:44-73`,
//! `ImportAssetsTag.java:139-152`,
//! `Helper.escapeExportname` Helper.java:251-256).

use ffdec_lib::flash::amf::amf3::Amf3Value as Amf3Amf3Value;
use ffdec_lib::flash::amf::amf3::amf3_value::Amf3Value;
use ffdec_lib::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use ffdec_lib::flash::tags::base::remove_tag::escape_exportname;
use ffdec_lib::flash::tags::import_assets_tag::ImportAssetsTag;
use ffdec_lib::flash::tags::import_assets2_tag::ImportAssets2Tag;
use ffdec_lib::flash::tags::place_object_tag::PlaceObjectTag;
use ffdec_lib::flash::tags::place_object3_tag::NewWithPartsInputs;
use ffdec_lib::flash::tags::place_object3_tag::PlaceObject3Tag;
use ffdec_lib::flash::tags::place_object4_tag::PlaceObject4Tag;
use ffdec_lib::flash::tags::remove_object_tag::RemoveObjectTag;
use ffdec_lib::flash::tags::remove_object2_tag::RemoveObject2Tag;
use ffdec_lib::flash::tags::tag::Tag;
use ffdec_lib::flash::tags::tag_stub::TagStub;
use ffdec_lib::flash::tags::tag_type_info::{KNOWN_TAG_CLASS_ROWS, known_tag_class_name};
use ffdec_lib::flash::types::clip_actions::ClipActions;
use ffdec_lib::flash::types::rgba::Rgba;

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
/// (tags2; Java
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

/// PlaceObjectTypeTag typed accessors (
/// tags2; Java `getClipActions` flag
/// gates, `getBackgroundColor` opaque gate,
/// `getAmfData` PlaceObject4 field).
#[test]
fn place_object_typed_accessors() {
    // PlaceObject3: flag-gated clip actions +
    // background color.
    let mut tag = PlaceObject3Tag::new();
    tag.clip_actions = Some(ClipActions::new());
    assert!(
        tag.get_clip_actions().is_none(),
        "flag off hides stored clip actions (Java)"
    );
    tag.set_place_flag_has_clip_actions(true);
    assert!(tag.get_clip_actions().is_some());
    tag.set_clip_actions(None);
    assert!(
        tag.get_clip_actions().is_none(),
        "cleared field reads None even with flag on"
    );

    tag.background_color = Some(Rgba::new(1, 2, 3, 255));
    assert!(tag.get_background_color().is_none(), "opaque flag off");
    tag.place_flag_opaque_background = true;
    assert_eq!(
        tag.get_background_color().map(|c| (c.red, c.green, c.blue)),
        Some((1, 2, 3))
    );
    assert!(tag.get_amf_data().is_none(), "v3 AMF data is null upstream");

    // PlaceObject4: AMF data field verbatim.
    let mut tag4 = PlaceObject4Tag::new();
    assert!(tag4.get_amf_data().is_none());
    tag4.amf_data = Some(
        Amf3Value::with_value(Some(&Amf3Amf3Value::Str("tail".to_string())))
            .expect("string AMF value valid"),
    );
    // Qualified: PlaceObject4Tag's inherent
    // `get_amf_data -> &Option<..>` shadows the trait method.
    assert_eq!(
        PlaceObjectTypeTag::get_amf_data(&tag4).map(|value| value.data().to_string()),
        Some("\"tail\"".to_string())
    );

    // PlaceObject (v1) defaults: null / no-op setters.
    let mut tag1 = PlaceObjectTag::new();
    assert!(tag1.get_clip_actions().is_none());
    assert!(tag1.get_background_color().is_none());
    assert!(tag1.get_amf_data().is_none());
    tag1.set_clip_actions(Some(ClipActions::new()));
    tag1.set_place_flag_has_clip_actions(true);
    assert!(
        tag1.get_clip_actions().is_none(),
        "v1 setters are no-ops upstream"
    );
}

/// PlaceObject3 parts constructor flag derivation
/// (tags2 slice 11; Java
/// PlaceObject3Tag.java:265-303) + RGBA hex parse.
#[test]
fn place_object3_parts_ctor_and_rgba_hex() {
    let tag = PlaceObject3Tag::new_with_parts(NewWithPartsInputs {
        place_flag_move: true,
        depth: 4,
        class_name: Some("Cls".to_string()),
        character_id: 12,
        matrix: None,
        color_transform: None,
        ratio: -1,
        name: None,
        clip_depth: -1,
        surface_filter_list: None,
        blend_mode: -1,
        bitmap_cache: None,
        visible: -1,
        background_color: None,
        clip_actions: None,
        place_flag_has_image: true,
    });
    assert!(tag.place_flag_move);
    assert!(tag.place_flag_has_class_name);
    assert!(tag.place_flag_has_character);
    assert!(tag.place_flag_has_image);
    assert!(!tag.place_flag_has_blend_mode, "blendMode -1 clears flag");
    assert!(!tag.place_flag_has_ratio);
    assert!(!tag.place_flag_has_visible);
    assert!(!tag.place_flag_has_cache_as_bitmap);
    assert_eq!(tag.bitmap_cache, 0);
    assert_eq!(tag.depth, 4);
    assert_eq!(tag.character_id, 12);
}

#[test]
fn rgba_hex_argb_parse() {
    assert_eq!(
        Rgba::from_hex_argb("#01020304"),
        Some(Rgba::new(2, 3, 4, 1))
    );
    assert_eq!(Rgba::from_hex_argb("01020304"), None);
    assert_eq!(Rgba::from_hex_argb("#0102"), None);
    assert_eq!(Rgba::from_hex_argb("#zz020304"), None);
    assert_eq!(
        Rgba::new(2, 3, 4, 1).to_hex_argb(),
        "#01020304",
        "hex round trip"
    );
}

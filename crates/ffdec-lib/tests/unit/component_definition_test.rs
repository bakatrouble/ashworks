// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ComponentDefinition.load`
//! (bundled XML schemas) + `Swf` document-class /
//! abc-index accessors.

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::ComponentDefinition;
use ffdec_lib::flash::xfl::component_definition::ComponentDefinitionError;

#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn tag_bytes(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let word = u32::from(id) << 6 | u32::try_from(payload.len()).unwrap();
    out.extend_from_slice(&word.to_le_bytes()[..2]);
    out.extend_from_slice(payload);
    out
}

#[expect(
    clippy::unwrap_used,
    reason = "test fixture bytes are valid by construction"
)]
fn swf_with_tags(tags: &[Vec<u8>]) -> Swf {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(10);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    for tag in tags {
        data.extend_from_slice(tag);
    }
    data.extend_from_slice(&tag_bytes(0, &[]));
    #[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
    let file_size = u32::try_from(data.len()).unwrap();
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    Swf::from_bytes(&data).unwrap()
}

#[test]
fn load_default_as3_schemas() {
    let swf = swf_with_tags(&[]);
    let definitions = ComponentDefinition::load_default(&swf);
    let button = definitions
        .iter()
        .find(|d| d.class_name == "fl.controls.Button")
        .expect("Button schema");
    assert_eq!(button.name, "Button");
    assert_eq!(button.width, 100);
    assert_eq!(button.height, 22);
    let label = button.parameter("label").expect("label parameter");
    assert_eq!(label.parameter_type, "String");
    assert_eq!(label.default_value, "Label");
    let placement = button
        .parameter("labelPlacement")
        .expect("labelPlacement parameter");
    assert_eq!(placement.parameter_type, "List");
    assert_eq!(
        placement.attribute("enumeration"),
        Some("left,right,top,bottom")
    );
    let icon = button.icon.as_ref().expect("Button icon");
    assert_eq!(icon.resource, "icons/Button.bin");
    assert_eq!(icon.attributes.get("width").map(String::as_str), Some("18"));
    // FLVPlayback 2.5 requires the DynamicStreamItem
    // variant class pack, absent here: filtered out.
    assert!(!definitions.iter().any(|d| d.name == "FLVPlayback 2.5"));
}

#[test]
fn load_as2_and_as1_schemas() {
    let swf = swf_with_tags(&[]);
    let as2 =
        ComponentDefinition::load(&swf, "as2_component_definitions.xml").expect("as2 schemas load");
    assert!(!as2.is_empty());
    assert!(as2.iter().any(|d| d.compiled));
    let accordion = as2
        .iter()
        .find(|d| d.class_name == "mx.containers.Accordion")
        .expect("Accordion schema");
    assert!(accordion.compiled);
    assert_eq!(accordion.width, 300);

    let as1 =
        ComponentDefinition::load(&swf, "as1_component_definitions.xml").expect("as1 schemas load");
    assert!(!as1.is_empty());
    let f5 =
        ComponentDefinition::load(&swf, "f5_smartclip_definitions.xml").expect("f5 schemas load");
    assert_eq!(f5.len(), 3);
    assert!(f5.iter().all(|d| d.smart_clip));
    // unknown resource is a typed error.
    assert_eq!(
        ComponentDefinition::load(&swf, "nope.xml").expect_err("unknown resource"),
        ComponentDefinitionError::UnknownResource
    );
}

#[test]
fn document_class_from_symbol_class_tag() {
    // SymbolClass (76): count=2, (0, "docClass"), (5, "Other").
    let mut payload: Vec<u8> = Vec::new();
    payload.extend_from_slice(&2u16.to_le_bytes());
    payload.extend_from_slice(&0u16.to_le_bytes());
    payload.extend_from_slice(b"docClass\0");
    payload.extend_from_slice(&5u16.to_le_bytes());
    payload.extend_from_slice(b"Other\0");
    let swf = swf_with_tags(&[tag_bytes(76, &payload)]);
    assert_eq!(swf.get_document_class().as_deref(), Some("docClass"));

    let plain = swf_with_tags(&[]);
    assert_eq!(plain.get_document_class(), None);
    assert!(plain.abc_list().is_empty());
    assert!(plain.abc_index().abcs().is_empty());
}

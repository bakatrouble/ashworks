// SPDX-License-Identifier: LGPL-3.0-or-later
//! BinaryDataInterface parent-chain naming
//! (FLEX-218 tags2 slice 2; Java
//! `PackedBinaryData.java:184-257`,
//! `DefineBinaryDataTag.java:255-297`).

use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
use ffdec_lib::flash::packers::packer::{Packer, PackerKind};
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::tags::base::packed_binary_data::PackedBinaryData;
use ffdec_lib::flash::tags::define_binary_data_tag::DefineBinaryDataTag;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;

fn range(data: Vec<u8>) -> ByteArrayRange {
    ByteArrayRange::new(std::sync::Arc::from(data))
}

fn plain_bytes() -> Vec<u8> {
    (0..200u32)
        .map(|i| u8::try_from(i % 241).unwrap_or(0))
        .collect()
}

/// Minimal parseable FWS image (one frame).
fn minimal_inner_bytes() -> Vec<u8> {
    fn tag_header(id: u16, len: usize) -> Vec<u8> {
        let code = (id << 6) | u16::try_from(len).unwrap_or(0);
        code.to_le_bytes().to_vec()
    }
    let mut body: Vec<u8> = Vec::new();
    body.extend(tag_header(9, 3));
    body.extend([0xff, 0x00, 0x00]);
    body.extend(tag_header(1, 0));
    body.extend(tag_header(0, 0));
    let mut out: Vec<u8> = Vec::new();
    out.extend(b"FWS");
    out.push(10);
    let total = 8 + 2 + 2 + 2 + body.len();
    out.extend(u32::try_from(total).unwrap_or(0).to_le_bytes());
    out.extend([0x08, 0x00]);
    out.extend(0x1800_u16.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(body);
    out
}

#[expect(clippy::expect_used, reason = "test helper encrypts a fixture")]
fn named_tag() -> DefineBinaryDataTag {
    let encrypted = PackerKind::MochiCrypt16Bit
        .encrypt(&plain_bytes(), None)
        .expect("encrypt fixture");
    let mut tag = DefineBinaryDataTag::new();
    tag.set_character_id(77);
    tag.export_name = Some("exp1".to_string());
    tag.class_names = vec!["com.example.Data".to_string()];
    tag.set_data_bytes(range(encrypted));
    tag
}

#[test]
fn binary_data_tag_side_naming() {
    let tag = named_tag();
    assert_eq!(tag.get_path_identifier(), "DefineBinaryData (77)");
    assert_eq!(tag.get_storages_path_identifier(), "binaryData[77]");
    assert_eq!(tag.top_level_character_id(), 77);
    assert_eq!(
        tag.get_export_file_name(),
        "DefineBinaryData_77_exp1_com.example.Data"
    );
    assert_eq!(
        tag.get_character_export_file_name(),
        "77_exp1_com.example.Data"
    );
    assert_eq!(
        tag.get_name(),
        "DefineBinaryData (chid: 77, exp: \"exp1\", cls: com.example.Data)"
    );
    assert_eq!(
        tag.get_class_export_file_name("com.example.Data"),
        "com.example.Data"
    );
}

#[test]
fn binary_data_level1_chain_naming() {
    let mut tag = named_tag();
    assert!(tag.unpack(PackerKind::MochiCrypt16Bit, None));
    let sub = tag.get_sub().expect("sub level");
    assert_eq!(sub.get_path_identifier(), "(Data - MochiCrypt 16bit)");
    assert_eq!(sub.display_name(), "(Data - MochiCrypt 16bit)");
    assert_eq!(sub.get_storages_path_identifier(), "data-mochicrypt16");
    assert_eq!(sub.top_level_character_id(), Some(77));
    assert_eq!(
        sub.get_export_file_name(),
        "DefineBinaryData_77_exp1_com.example.Data_mochicrypt16"
    );
    assert_eq!(
        sub.get_character_export_file_name(),
        "77_exp1_com.example.Data_mochicrypt16"
    );
    assert_eq!(
        sub.get_name(),
        "DefineBinaryData (chid: 77, exp: \"exp1\", cls: com.example.Data) / MochiCrypt 16bit"
    );
    assert_eq!(
        sub.get_class_export_file_name("com.example.Data"),
        "data-mochicrypt16_com.example.Data"
    );
}

#[test]
fn binary_data_level2_chain_naming() {
    let mut tag = named_tag();
    assert!(tag.unpack(PackerKind::MochiCrypt16Bit, None));
    let encrypted2 = PackerKind::MochiCrypt32Bit
        .encrypt(&plain_bytes(), None)
        .expect("encrypt fixture 2");
    let sub = tag.sub.as_deref_mut().expect("sub level mut");
    sub.set_data_bytes(range(encrypted2));
    assert!(sub.unpack(PackerKind::MochiCrypt32Bit, None));
    let sub2 = tag
        .get_sub()
        .expect("sub level")
        .get_sub()
        .expect("sub-sub level");
    // Path id stays single-level (Java quirk).
    assert_eq!(sub2.get_path_identifier(), "(Data - MochiCrypt 32bit)");
    assert_eq!(sub2.get_storages_path_identifier(), "data-mochicrypt32");
    assert_eq!(sub2.top_level_character_id(), Some(77));
    assert_eq!(
        sub2.get_export_file_name(),
        "DefineBinaryData_77_exp1_com.example.Data_mochicrypt16_mochicrypt32"
    );
    assert_eq!(
        sub2.get_name(),
        "DefineBinaryData (chid: 77, exp: \"exp1\", cls: com.example.Data) / MochiCrypt 16bit / MochiCrypt 32bit"
    );
    assert_eq!(
        sub2.get_class_export_file_name("com.example.Data"),
        "data-mochicrypt16_data-mochicrypt32_com.example.Data"
    );
}

#[test]
fn binary_data_modified_chain_and_packed_inner_swf() {
    let mut tag = DefineBinaryDataTag::new();
    tag.set_character_id(5);
    tag.set_data_bytes(range(
        PackerKind::MochiCrypt16Bit
            .encrypt(&plain_bytes(), None)
            .expect("encrypt fixture 3"),
    ));
    tag.set_modified(false);
    assert!(tag.unpack(PackerKind::MochiCrypt16Bit, None));
    assert!(!tag.is_modified());
    tag.sub
        .as_deref_mut()
        .expect("sub")
        .set_data_bytes(range(vec![1, 2, 3]));
    assert!(tag.is_modified(), "modified sub marks the tag");

    // Packed-level inner SWF round trip.
    let mut packed = PackedBinaryData::new(ByteArrayRange::empty());
    assert!(packed.get_inner_swf().is_none());
    packed.set_inner_swf(Some(Box::new(
        Swf::from_bytes(&minimal_inner_bytes()).expect("inner parses"),
    )));
    assert!(packed.get_inner_swf().is_some());
}

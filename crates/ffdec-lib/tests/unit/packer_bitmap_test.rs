// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tags-lane slice 9 tests: packers
//! (`flash/packers/*`, `PackedBinaryData.pack`)
//! and BITMAPDATA writers.

use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
use ffdec_lib::flash::packers::packer::{Packer, PackerKind, available_packers};
use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::swf_output_stream::SwfOutputStream;
use ffdec_lib::flash::tags::base::packed_binary_data::PackedBinaryData;
use ffdec_lib::flash::tags::define_binary_data_tag::DefineBinaryDataTag;
use ffdec_lib::flash::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
use ffdec_lib::flash::tags::resolved_tag::ResolvedTag;
use ffdec_lib::flash::types::alpha_bitmap_data::AlphaBitmapData;
use ffdec_lib::flash::types::bitmap_data::BitmapData;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;

fn range(data: Vec<u8>) -> ByteArrayRange {
    ByteArrayRange::new(std::sync::Arc::from(data))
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

#[expect(clippy::expect_used, reason = "test helper builds in-memory SWF bytes")]
fn outer_with(tag: DefineBinaryDataTag) -> Swf {
    let mut outer = Swf::from_bytes(&minimal_inner_bytes()).expect("outer parses");
    outer.tags.push(ResolvedTag::DefineBinaryData(tag));
    outer
}

fn last_binary_data(outer: &Swf) -> &DefineBinaryDataTag {
    match outer.tags.last() {
        Some(ResolvedTag::DefineBinaryData(tag)) => tag,
        other => panic!("expected trailing DefineBinaryData, got {other:?}"),
    }
}

#[test]
fn packer_registry_identity() {
    let kinds = available_packers();
    assert_eq!(
        kinds.iter().map(PackerKind::identifier).collect::<Vec<_>>(),
        vec!["mochicrypt16", "mochicrypt32", "harmanair", "harmanair_key"]
    );
    assert_eq!(
        kinds.iter().map(PackerKind::name).collect::<Vec<_>>(),
        vec![
            "MochiCrypt 16bit",
            "MochiCrypt 32bit",
            "Harman AIR SDK",
            "Harman AIR SDK with custom key"
        ]
    );
    assert_eq!(
        kinds.iter().map(PackerKind::uses_key).collect::<Vec<_>>(),
        vec![false, false, false, true]
    );
    // Harman suitability: short data definitely not, longer unknown.
    assert_eq!(
        PackerKind::HarmanAir.suitable_for_data(&[0u8; 31]),
        Some(false)
    );
    assert_eq!(PackerKind::HarmanAir.suitable_for_data(&[0u8; 32]), None);
    assert_eq!(PackerKind::MochiCrypt16Bit.suitable_for_data(&[]), None);
}

#[test]
fn mochi_packers_round_trip() {
    let payload: Vec<u8> = (0..300u32)
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    for kind in [PackerKind::MochiCrypt16Bit, PackerKind::MochiCrypt32Bit] {
        let encrypted = kind.encrypt(&payload, None).expect("encrypt");
        assert_ne!(encrypted, payload);
        let decrypted = kind.decrypt(&encrypted, None).expect("decrypt");
        assert_eq!(decrypted, payload, "mochi round trip for {kind:?}");
    }
    // Below the trailer length the XOR refuses.
    assert!(
        PackerKind::MochiCrypt16Bit
            .decrypt(&[1, 2, 3], None)
            .is_none()
    );
    assert!(
        PackerKind::MochiCrypt32Bit
            .decrypt(&[1, 2, 3], None)
            .is_none()
    );
    // Garbage that fails zlib inflation decrypts to None.
    assert!(
        PackerKind::MochiCrypt16Bit
            .decrypt(&[0xaau8; 64], None)
            .is_none()
    );
}

#[test]
fn harman_packers_round_trip() {
    let payload = b"embedded swf payload bytes for harman".to_vec();
    let encrypted = PackerKind::HarmanAir
        .encrypt(&payload, None)
        .expect("harman encrypt");
    assert_eq!(
        PackerKind::HarmanAir
            .decrypt(&encrypted, None)
            .expect("harman decrypt"),
        payload
    );

    let keyed = PackerKind::HarmanAirWithKey
        .encrypt(&payload, Some("secret"))
        .expect("harman-key encrypt");
    assert_eq!(
        PackerKind::HarmanAirWithKey
            .decrypt(&keyed, Some("secret"))
            .expect("harman-key decrypt"),
        payload
    );
    assert_ne!(
        PackerKind::HarmanAirWithKey.decrypt(&keyed, Some("wrong")),
        Some(payload.clone())
    );
}

#[test]
fn packed_binary_data_unpack_pack_round_trip() {
    let plain: Vec<u8> = (0..500u32)
        .map(|i| u8::try_from(i % 253).unwrap_or(0))
        .collect();
    let encrypted = PackerKind::MochiCrypt16Bit
        .encrypt(&plain, None)
        .expect("encrypt fixture");
    let mut packed = PackedBinaryData::new(
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::sync::Arc::from(
            encrypted,
        )),
    );
    assert!(packed.unpack(PackerKind::MochiCrypt16Bit, None));
    let sub = packed.get_sub().expect("sub level");
    assert_eq!(sub.get_data_bytes().get_range_data(), plain);
    // Mutate the sub payload, re-pack, re-unpack fresh.
    let mutated: Vec<u8> = plain.iter().map(|byte| byte.wrapping_add(1)).collect();
    if let Some(sub) = packed.get_sub_mut() {
        sub.set_data_bytes(
            ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::sync::Arc::from(
                mutated.clone(),
            )),
        );
    }
    assert!(packed.pack());
    let mut reparsed = PackedBinaryData::new(packed.get_data_bytes().clone());
    assert!(reparsed.unpack(PackerKind::MochiCrypt16Bit, None));
    assert_eq!(
        reparsed
            .get_sub()
            .expect("sub")
            .get_data_bytes()
            .get_range_data(),
        mutated
    );
    // No sub level: pack refuses (Java false).
    let mut bare =
        PackedBinaryData::new(ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::empty());
    assert!(!bare.pack());
}

#[test]
fn define_binary_data_pack_unpack_and_swf_detection() {
    let plain: Vec<u8> = (0..200u32)
        .map(|i| u8::try_from(i % 241).unwrap_or(0))
        .collect();
    let encrypted = PackerKind::HarmanAirWithKey
        .encrypt(&plain, Some("k"))
        .expect("encrypt fixture");
    let mut tag = DefineBinaryDataTag::new();
    tag.set_character_id(77);
    tag.set_data_bytes(
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::sync::Arc::from(
            encrypted,
        )),
    );
    assert!(tag.unpack(PackerKind::HarmanAirWithKey, Some("k".to_string())));
    assert_eq!(tag.get_used_packer(), Some(PackerKind::HarmanAirWithKey));
    assert_eq!(tag.get_packer_key(), Some("k"));
    assert_eq!(
        tag.get_sub()
            .expect("sub")
            .get_data_bytes()
            .get_range_data(),
        plain
    );
    assert!(tag.pack());
    assert_eq!(tag.get_character_id(), 77);

    // SWF signature detection (>8 bytes, FWS/CWS/ZWS family).
    let mut swf_tag = DefineBinaryDataTag::new();
    let mut bytes = b"FWS".to_vec();
    bytes.extend(std::iter::repeat_n(0u8, 10));
    swf_tag.set_data_bytes(
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::sync::Arc::from(
            bytes,
        )),
    );
    assert!(swf_tag.is_swf_data());
    swf_tag.set_data_bytes(
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::sync::Arc::from(
            b"FWS".to_vec(),
        )),
    );
    assert!(!swf_tag.is_swf_data());
}

#[test]
fn bitmap_data_writers_exact_bytes() {
    // 24-bit: two 1x1 rows, no padding (4 % 4 == 0).
    let data24 = BitmapData {
        bitmap_pixel_data_pix24: vec![0x0102_0304, 0x0506_0708],
        ..BitmapData::default()
    };
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_bitmap_data(&data24, DefineBitsLosslessTag::FORMAT_24BIT_RGB, 1, 2)
        .expect("write 24bit");
    assert_eq!(sos.finish(), vec![1, 2, 3, 4, 5, 6, 7, 8]);

    // 15-bit: one 3x1 row of 2-byte pixels pads to 8 bytes.
    let data15 = BitmapData {
        bitmap_pixel_data_pix15: vec![0x0018_0000, 0, 0],
        ..BitmapData::default()
    };
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_bitmap_data(&data15, DefineBitsLosslessTag::FORMAT_15BIT_RGB, 3, 1)
        .expect("write 15bit");
    assert_eq!(sos.finish(), vec![12, 0x00, 0, 0, 0, 0, 0, 0]);

    // Alpha: ARGB ints verbatim, no padding.
    let alpha = AlphaBitmapData {
        bitmap_pixel_data: vec![0xA1B2_C3D4u32.cast_signed()],
    };
    let mut sos = SwfOutputStream::new(10, "UTF-8");
    sos.write_alpha_bitmap_data(&alpha, 0, 1, 1)
        .expect("write alpha");
    assert_eq!(sos.finish(), vec![0xa1, 0xb2, 0xc3, 0xd4]);
}

#[test]
fn load_embedded_swf_garbage_leaves_no_inner() {
    let mut tag = DefineBinaryDataTag::new();
    tag.set_data_bytes(range(vec![0xaau8; 32]));
    tag.load_embedded_swf();
    assert!(tag.get_inner_swf().is_none());
}

#[test]
fn save_nested_define_binary_data_packed_round_trip() {
    // Embedded SWF packed with MochiCrypt16: load,
    // modify the inner SWF, save nested, and the
    // outer payload decrypts to a parseable SWF.
    let inner_bytes = minimal_inner_bytes();
    let encrypted = PackerKind::MochiCrypt16Bit
        .encrypt(&inner_bytes, None)
        .expect("encrypt inner");
    let mut tag = DefineBinaryDataTag::new();
    tag.set_character_id(9);
    tag.set_data_bytes(range(encrypted));
    tag.used_packer = Some(PackerKind::MochiCrypt16Bit);
    tag.load_embedded_swf();
    assert!(tag.get_inner_swf().is_some(), "inner SWF loaded");
    assert!(tag.inner_swf_in_sub, "loaded from the packed sub level");
    if let Some(inner) = tag.inner_swf.as_deref_mut() {
        inner.tags[0].tag_mut().set_modified(true);
    }
    assert!(tag.is_modified(), "inner modification marks the tag");

    let mut outer = outer_with(tag);
    outer.save_nested_define_binary_data();
    let dbd = last_binary_data(&outer);
    assert!(dbd.tag.is_modified(), "outer tag marked modified");
    let inner = dbd.get_inner_swf().expect("inner retained");
    assert!(
        inner.tags.iter().all(|tag| !tag.tag().is_modified()),
        "inner modified state cleared"
    );
    let decrypted = PackerKind::MochiCrypt16Bit
        .decrypt(&dbd.binary_data.get_range_data(), None)
        .expect("outer payload decrypts");
    Swf::from_bytes(&decrypted).expect("saved inner parses as SWF");
}

#[test]
fn save_nested_define_binary_data_plain_round_trip() {
    // Unpacked embedded SWF: saved bytes land in
    // the tag payload directly.
    let mut tag = DefineBinaryDataTag::new();
    tag.set_data_bytes(range(minimal_inner_bytes()));
    tag.load_embedded_swf();
    assert!(tag.get_inner_swf().is_some(), "inner SWF loaded");
    assert!(!tag.inner_swf_in_sub);
    if let Some(inner) = tag.inner_swf.as_deref_mut() {
        inner.tags[0].tag_mut().set_modified(true);
    }

    let mut outer = outer_with(tag);
    outer.save_nested_define_binary_data();
    let dbd = last_binary_data(&outer);
    Swf::from_bytes(&dbd.binary_data.get_range_data()).expect("saved payload parses as SWF");
    assert!(
        dbd.get_inner_swf()
            .expect("inner retained")
            .tags
            .iter()
            .all(|tag| !tag.tag().is_modified())
    );
}

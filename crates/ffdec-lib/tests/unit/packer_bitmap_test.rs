// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tags-lane slice 9 tests: packers
//! (`flash/packers/*`, `PackedBinaryData.pack`)
//! and BITMAPDATA writers.

use ffdec_lib::flash::packers::packer::{Packer, PackerKind, available_packers};
use ffdec_lib::flash::swf_output_stream::SwfOutputStream;
use ffdec_lib::flash::tags::base::packed_binary_data::PackedBinaryData;
use ffdec_lib::flash::tags::define_binary_data_tag::DefineBinaryDataTag;
use ffdec_lib::flash::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
use ffdec_lib::flash::types::alpha_bitmap_data::AlphaBitmapData;
use ffdec_lib::flash::types::bitmap_data::BitmapData;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;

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
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::rc::Rc::from(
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
            ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::rc::Rc::from(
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
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::rc::Rc::from(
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
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::rc::Rc::from(bytes)),
    );
    assert!(swf_tag.is_swf_data());
    swf_tag.set_data_bytes(
        ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange::new(std::rc::Rc::from(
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

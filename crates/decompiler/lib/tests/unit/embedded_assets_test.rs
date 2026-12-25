// SPDX-License-Identifier: LGPL-3.0-or-later
//! Embedded-asset `assets.swf` synthesis tests
//! sprite dependency
//! closure, DefineBits conversion/skip,
//! companion tags, determinism, and the
//! `export_embedded_assets` wiring.

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_avm2::abc::types::traits::trait_convert::ScriptPack;
use ffdec_avm2::exporters::script::as3_script_exporter::embedded::{
    export_embedded_assets, synthesize_assets_swf,
};
use ffdec_avm2::exporters::settings::script_export_settings::ScriptExportSettings;
use ffdec_avm2::swf_abc::SwfAbcExt;
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::resolved_tag::ResolvedTag;

use super::as3_script_exporter_test::{file_attributes_as3, swf_with_tags, tag_bytes};

pub(super) fn rect_bytes(x_max: i32, y_max: i32) -> Vec<u8> {
    // Nbits=15, Xmin=0, Ymin=0, MSB-first packing.
    let mut bits: Vec<u8> = Vec::new();
    let push_bits = |value: u32, count: usize, bits: &mut Vec<u8>| {
        for shift in (0..count).rev() {
            bits.push(((value >> shift) & 1) as u8);
        }
    };
    push_bits(15, 5, &mut bits);
    push_bits(0, 15, &mut bits);
    push_bits(u32::try_from(x_max).unwrap_or(0), 15, &mut bits);
    push_bits(0, 15, &mut bits);
    push_bits(u32::try_from(y_max).unwrap_or(0), 15, &mut bits);
    let mut out = vec![0u8; bits.len().div_ceil(8)];
    for (i, bit) in bits.iter().enumerate() {
        if *bit == 1 {
            out[i / 8] |= 1 << (7 - (i % 8));
        }
    }
    out
}

fn define_shape_with_bitmap_fill(shape_id: u16, bitmap_id: u16) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&shape_id.to_le_bytes());
    payload.extend_from_slice(&rect_bytes(1000, 1000));
    payload.push(1); // one fill style
    payload.push(0x41); // ClippedBitmap
    payload.extend_from_slice(&bitmap_id.to_le_bytes());
    payload.extend_from_slice(&[0, 0, 0, 0, 0]); // zero MATRIX
    payload.push(0); // no line styles
    payload.push(0x00); // EndShapeRecord
    tag_bytes(2, &payload)
}

pub(super) fn define_bits_jpeg2(id: u16, data: &[u8]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    payload.extend_from_slice(data);
    tag_bytes(21, &payload)
}

fn define_bits(id: u16, data: &[u8]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    payload.extend_from_slice(data);
    tag_bytes(6, &payload)
}

fn define_sprite(id: u16, placed_character: u16) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    payload.extend_from_slice(&1u16.to_le_bytes());
    // PlaceObject2 HasCharacter (flags read
    // MSB-first: clipActions..character..move,
    // so HasCharacter-only is 0x02), depth 1.
    payload.extend_from_slice(&tag_bytes(
        26,
        &[
            0x02,
            1,
            0,
            u8::try_from(placed_character).unwrap_or(0),
            u8::try_from(placed_character >> 8).unwrap_or(0),
        ],
    ));
    payload.extend_from_slice(&tag_bytes(1, &[]));
    payload.extend_from_slice(&tag_bytes(0, &[]));
    tag_bytes(39, &payload)
}

fn define_sound(id: u16, format: u8) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&id.to_le_bytes());
    payload.push((format << 4) | 0x0F);
    payload.extend_from_slice(&100u32.to_le_bytes());
    payload.extend_from_slice(&[0xAA; 8]);
    tag_bytes(14, &payload)
}

fn define_scaling_grid(character_id: u16) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&character_id.to_le_bytes());
    payload.extend_from_slice(&rect_bytes(100, 100));
    tag_bytes(78, &payload)
}

fn symbols(bytes: &[u8]) -> (Swf, HashMap<String, i32>) {
    let swf = Swf::from_bytes(bytes).expect("assets.swf parses");
    let mut map: HashMap<String, i32> = HashMap::new();
    for tag in &swf.tags {
        if let ResolvedTag::ExportAssets(assets) = tag {
            for (name, id) in assets.names.iter().zip(&assets.tags) {
                map.insert(name.clone(), *id);
            }
        }
    }
    (swf, map)
}

fn assert_character(swf: &Swf, id: i32) {
    assert!(swf.get_character(id).is_some(), "character {id} missing");
}

#[test]
fn assets_swf_includes_sprite_deps_companions_and_symbols() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        define_bits_jpeg2(3, &[0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2]),
        define_shape_with_bitmap_fill(2, 3),
        define_scaling_grid(2),
        define_sprite(4, 2),
        define_sound(5, 0),
    ]);
    let sprite = swf.get_character(4).expect("sprite");
    let sound = swf.get_character(5).expect("sound");
    let bytes = synthesize_assets_swf(&swf, &[sprite, sound]).expect("synthesis");

    let (out, symbols) = symbols(&bytes);
    assert_eq!(out.frame_count, 1);
    assert!(
        matches!(out.get_character(4), Some(ResolvedTag::DefineSprite(_))),
        "sprite missing"
    );
    assert_character(&out, 2);
    assert_character(&out, 3);
    assert_character(&out, 5);
    // ScalingGrid companion of shape 2 rides along.
    assert!(
        out.tags
            .iter()
            .any(|t| matches!(t, ResolvedTag::DefineScalingGrid(_))),
        "companion missing"
    );
    assert_eq!(symbols.get("symbol4"), Some(&4));
    assert_eq!(symbols.get("symbol2"), Some(&2));
    assert_eq!(symbols.get("symbol3"), Some(&3));
    assert_eq!(symbols.get("symbol5"), Some(&5));
    assert_eq!(symbols.len(), 4, "{symbols:?}");
}

#[test]
fn assets_swf_definebits_without_jpeg_tables_is_skipped() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        define_bits(6, &[0xFF, 0xD8, 1, 2, 3]),
        define_sprite(4, 6),
    ]);
    let sprite = swf.get_character(4).expect("sprite");
    let bytes = synthesize_assets_swf(&swf, &[sprite]).expect("synthesis");
    let (out, symbols) = symbols(&bytes);
    assert!(out.get_character(6).is_none(), "DefineBits must be skipped");
    assert!(!symbols.contains_key("symbol6"), "{symbols:?}");
    assert_eq!(symbols.get("symbol4"), Some(&4));
}

#[test]
fn assets_swf_definebits_with_tables_converts_to_jpeg2() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        tag_bytes(8, &[0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 9, 9]),
        define_bits(6, &[0xFF, 0xDA, 0, 4, 1, 2]),
        define_sprite(4, 6),
    ]);
    let sprite = swf.get_character(4).expect("sprite");
    let bytes = synthesize_assets_swf(&swf, &[sprite]).expect("synthesis");
    let (out, symbols) = symbols(&bytes);
    match out.get_character(6) {
        Some(ResolvedTag::DefineBitsJpeg2(tag)) => {
            assert!(!tag.image_data.get_range_data().is_empty());
        }
        other => panic!("expected JPEG2 conversion, got {other:?}"),
    }
    assert_eq!(symbols.get("symbol6"), Some(&6));
}

#[test]
fn assets_swf_synthesis_is_deterministic() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        define_bits_jpeg2(3, &[0xFF, 0xD8, 1, 2]),
        define_shape_with_bitmap_fill(2, 3),
        define_sprite(4, 2),
        define_sound(5, 0),
    ]);
    let sprite = swf.get_character(4).expect("sprite");
    let sound = swf.get_character(5).expect("sound");
    let first = synthesize_assets_swf(&swf, &[sprite, sound]).expect("first");
    let second = synthesize_assets_swf(&swf, &[sprite, sound]).expect("second");
    assert_eq!(first, second);
}

pub(super) fn symbol_class_tag(pairs: &[(u16, &str)]) -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&u16::try_from(pairs.len()).unwrap().to_le_bytes());
    for (id, name) in pairs {
        payload.extend_from_slice(&id.to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.push(0);
    }
    tag_bytes(76, &payload)
}

#[test]
fn export_embedded_assets_writes_assets_swf_for_sprite_and_sound() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        symbol_class_tag(&[(4, "pack.SpriteCls"), (5, "pack.SoundCls")]),
        define_bits_jpeg2(3, &[0xFF, 0xD8, 1, 2]),
        define_shape_with_bitmap_fill(2, 3),
        define_sprite(4, 2),
        define_sound(5, 0),
    ]);
    let abc = Rc::new(super::as3_script_exporter_test::fixture_abc(vec![]));
    let pack = |script_name: &str| ScriptPack {
        package_name: "pack".to_string(),
        script_name: script_name.to_string(),
        namespace_suffix: String::new(),
        abc: abc.clone(),
        script_index: 0,
        trait_indices: Vec::new(),
        is_simple: true,
    };
    let packs = vec![pack("SpriteCls"), pack("SoundCls")];
    let indexing = swf.abc_index();
    let files = export_embedded_assets(&swf, &packs, &ScriptExportSettings::default(), &indexing);
    let assets = files
        .iter()
        .find(|f| f.file_name == "_assets/assets.swf")
        .expect("assets.swf exported");
    assert!(!assets.data.is_empty());
    let (_out, symbols) = symbols(&assets.data);
    assert_eq!(symbols.get("symbol4"), Some(&4));
    assert_eq!(symbols.get("symbol5"), Some(&5));
}

#[test]
fn mp3_sound_file_name_has_dot_extension() {
    // Regression: files were written as
    // `5_pack.SndClmp3` while the [Embed] line
    // referenced `5_pack.SndCls.mp3`.
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        symbol_class_tag(&[(5, "pack.SndCls")]),
        define_sound(5, 2),
    ]);
    let abc = Rc::new(super::as3_script_exporter_test::fixture_abc(vec![]));
    let packs = vec![ScriptPack {
        package_name: "pack".to_string(),
        script_name: "SndCls".to_string(),
        namespace_suffix: String::new(),
        abc: abc.clone(),
        script_index: 0,
        trait_indices: Vec::new(),
        is_simple: true,
    }];
    let files = export_embedded_assets(
        &swf,
        &packs,
        &ScriptExportSettings::default(),
        &swf.abc_index(),
    );
    assert!(
        files
            .iter()
            .any(|f| f.file_name == "_assets/5_pack.SndCls.mp3"),
        "mp3 file missing: {:?}",
        files
            .iter()
            .map(|f| f.file_name.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        !files.iter().any(|f| f.file_name.ends_with("SndClmp3")),
        "dotless legacy name present"
    );
}

fn fla_mode_asset_files(pairs: &[(u16, &str)], scripts: &[&str]) -> Vec<String> {
    use ffdec_avm2::exporters::settings::script_export_settings::ScriptExportFlags;
    use ffdec_swf::exporters::modes::script_export_mode::ScriptExportMode;
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        symbol_class_tag(pairs),
        define_bits_jpeg2(3, &[0xFF, 0xD8, 1, 2]),
        define_shape_with_bitmap_fill(2, 3),
        define_sprite(4, 2),
    ]);
    let abc = Rc::new(super::as3_script_exporter_test::fixture_abc(vec![]));
    let packs: Vec<ScriptPack> = scripts
        .iter()
        .map(|name| ScriptPack {
            package_name: "pack".to_string(),
            script_name: (*name).to_string(),
            namespace_suffix: String::new(),
            abc: abc.clone(),
            script_index: 0,
            trait_indices: Vec::new(),
            is_simple: true,
        })
        .collect();
    let settings = ScriptExportSettings::new(
        ScriptExportMode::As,
        ScriptExportFlags::EXPORT_EMBED_FLA_MODE,
        Some("/_assets/".to_string()),
    );
    export_embedded_assets(&swf, &packs, &settings, &swf.abc_index())
        .into_iter()
        .map(|f| f.file_name)
        .collect()
}

#[test]
fn fla_mode_exports_assets_swf_for_multi_class_sprites() {
    // `[Embed(source=".../assets.swf", symbol=...)]` survives in FLA
    // mode for a character bound to several classes, so the symbol
    // must be present for the class to recompile.
    let files = fla_mode_asset_files(&[(4, "pack.A"), (4, "pack.B")], &["A", "B"]);
    assert!(
        files.iter().any(|f| f == "_assets/assets.swf"),
        "assets.swf missing: {files:?}"
    );
}

#[test]
fn fla_mode_skips_assets_swf_for_single_class_sprites() {
    let files = fla_mode_asset_files(&[(4, "pack.A")], &["A"]);
    assert!(
        !files.iter().any(|f| f.ends_with("assets.swf")),
        "unexpected assets.swf: {files:?}"
    );
}

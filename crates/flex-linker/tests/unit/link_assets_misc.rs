//! Sprite/sound/binary asset tests.
use crate::link_common::{link_one_asset, sdk_asset};
use flex_linker::link::{
    AssetKind, EmbedAsset, LinkConfig, LinkUnit, css_embed_asset_order, link_with_assets,
    minimal_abc_bytes, symbol_class_order,
};
use std::collections::HashSet;
#[test]
fn scale9_png_emits_sprite_and_scaling_grid() {
    let raw = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    let asset = EmbedAsset::new(
        "assets.Scale9Icon",
        AssetKind::Png {
            compress: false,
            quality: None,
            scale9: Some((4.0, 4.0, 15.0, 15.0)),
            smoothing: true,
        },
        raw,
    );
    let (bytes, mem) = link_one_asset(&asset);
    for want in [
        "DefineBitsLossless",
        "DefineShape",
        "DefineSprite",
        "DefineScalingGrid",
    ] {
        assert!(mem.tag_names.contains(&want.to_string()), "missing {want}");
    }
    // Symbol binds the sprite (not the bare bits).
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let mut sprite_id = None;
    let mut grid_id = None;
    for tag in &movie.tags {
        match tag {
            swf::Tag::DefineSprite(sprite) => {
                sprite_id = Some(sprite.id);
                assert_eq!(sprite.num_frames, 1);
                assert_eq!(sprite.tags.len(), 1, "single PlaceObject body");
            }
            swf::Tag::DefineScalingGrid { id, .. } => grid_id = Some(*id),
            swf::Tag::SymbolClass(links) => {
                assert_eq!(links.len(), 2);
                assert_eq!(links[0].class_name.as_bytes(), b"assets.Scale9Icon");
                assert_eq!(links[1].class_name.as_bytes(), b"Main");
            }
            _ => {}
        }
    }
    assert_eq!(sprite_id, grid_id, "grid targets the sprite");
}

#[test]
fn mp3_asset_emits_definesound() {
    // Synthetic MPEG1 Layer-III, 128 kbps, 44.1 kHz stereo.
    let mut raw = Vec::new();
    for _ in 0..3 {
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        raw.extend_from_slice(&frame);
    }
    let asset = EmbedAsset::new("assets.Click", AssetKind::Mp3, raw.clone());
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineSound".to_string()));
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    match &movie.tags[3] {
        swf::Tag::DefineSound(sound) => {
            assert_eq!(sound.id, 1);
            assert_eq!(sound.format.compression, swf::AudioCompression::Mp3);
            assert_eq!(sound.num_samples, 3 * 1152);
            assert_eq!(&sound.data[..2], &[0, 0], "skip header");
            assert_eq!(&sound.data[2..], raw.as_slice());
        }
        other => panic!("expected DefineSound, got {other:?}"),
    }
}

#[test]
fn svg_asset_emits_definesprite() {
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="80"><rect x="10" y="10" width="30" height="20" fill="red"/></svg>"#.to_vec();
    let asset = EmbedAsset::new("assets.RedRect", AssetKind::Svg, svg);
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineSprite".to_string()));
    assert!(mem.tag_names.contains(&"DefineShape".to_string()));
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    // Reference layout: shapes are frame-level defines, the sprite
    // shell holds only the PlaceObject.
    match &movie.tags[3] {
        swf::Tag::DefineShape(shape) => {
            assert_eq!(shape.id, 1);
        }
        other => panic!("expected DefineShape, got {other:?}"),
    }
    match &movie.tags[4] {
        swf::Tag::DefineSprite(sprite) => {
            assert_eq!(sprite.id, 2);
            assert_eq!(sprite.num_frames, 0);
            let places = sprite
                .tags
                .iter()
                .filter(|t| matches!(t, swf::Tag::PlaceObject(_)))
                .count();
            assert_eq!(places, 1);
            assert!(
                sprite
                    .tags
                    .iter()
                    .all(|t| matches!(t, swf::Tag::PlaceObject(_))),
                "sprite holds only placements"
            );
        }
        other => panic!("expected DefineSprite, got {other:?}"),
    }
}

#[test]
fn binary_asset_emits_definebinarydata() {
    let payload = b"<config><locale>en_US</locale></config>".to_vec();
    let asset = EmbedAsset::new("assets.Config", AssetKind::Binary, payload.clone());
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineBinaryData".to_string()));
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    match &movie.tags[3] {
        swf::Tag::DefineBinaryData(data) => {
            assert_eq!(data.id, 1);
            assert_eq!(data.data, payload.as_slice());
        }
        other => panic!("expected DefineBinaryData, got {other:?}"),
    }
}

#[test]
fn mixed_assets_share_one_symbolclass() {
    let roboto = sdk_asset(
        "frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf",
    );
    let logo = sdk_asset(
        "frameworks/projects/spark/asdoc/en_US/spark/components/examples/assets/logo.jpg",
    );
    let mut mp3 = Vec::new();
    for _ in 0..2 {
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        mp3.extend_from_slice(&frame);
    }
    let assets = vec![
        EmbedAsset::new(
            "assets.MyFont",
            AssetKind::Font {
                face_index: 0,
                unicode_range: Some("U+0041".to_string()),
                full_charset: false,
                define_font3: true,
                define_font4_passthrough: false,
                alias: None,
                declared_style: None,
            },
            roboto,
        ),
        EmbedAsset::new(
            "assets.Logo",
            AssetKind::Jpeg {
                scale9: None,
                smoothing: false,
            },
            logo,
        ),
        EmbedAsset::new("assets.Click", AssetKind::Mp3, mp3),
        EmbedAsset::new("assets.Config", AssetKind::Binary, b"<x/>".to_vec()),
    ];
    let units = vec![LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true)];
    let bytes = link_with_assets(
        &units,
        &LinkConfig::default(),
        None,
        &HashSet::new(),
        None,
        &assets,
    )
    .unwrap();
    let mem = flex_swf::roundtrip::roundtrip_bytes(
        &bytes,
        &flex_swf::roundtrip::RoundTripOptions::default(),
    )
    .unwrap();
    assert_eq!(mem.reencoded, bytes);
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let symbols = movie
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::SymbolClass(links) => Some(links),
            _ => None,
        })
        .expect("SymbolClass");
    assert_eq!(symbols.len(), 5, "root + 4 embeds");
    // Asset (input) order over the asset class names, then the root.
    let insertion = [
        "assets.MyFont",
        "assets.Logo",
        "assets.Click",
        "assets.Config",
    ];
    let expected: Vec<(&str, u16)> = flex_linker::link::symbol_class_emit_order(
        &insertion
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
    )
    .iter()
    .map(|&slot| {
        (
            insertion[slot],
            u16::try_from(slot + 1).expect("four assets"),
        )
    })
    .chain(std::iter::once(("Main", 0)))
    .collect();
    let got: Vec<(&[u8], u16)> = symbols
        .iter()
        .map(|l| (l.class_name.as_bytes(), l.id))
        .collect();
    for (i, (name, id)) in expected.iter().enumerate() {
        assert_eq!(got[i].0, name.as_bytes(), "slot {i}");
        assert_eq!(got[i].1, *id, "slot {i}");
    }
    // Ids are sequential from 1 in asset order (DefineFontName takes
    // no character id: font 1, jpeg 2, mp3 3, binary 4).
    let mut sorted: Vec<u16> = got.iter().map(|(_, id)| *id).collect();
    sorted.sort_unstable();
    assert_eq!(sorted, vec![0, 1, 2, 3, 4]);
}

fn probe_names(row: &[&str]) -> Vec<String> {
    row.iter().map(std::string::ToString::to_string).collect()
}

/// Per-unit Assets order (input order at every level).
fn probe_assets_order(row: &[&str]) -> Vec<String> {
    css_embed_asset_order(&probe_names(row))
        .into_iter()
        .map(|i| row[i].to_string())
        .collect()
}

/// Full chain: Assets order feeds the frame `class2tag` walk; pad with
/// distinct non-embed frame entries to the probe totals.
fn probe_frame_order(row: &[&str], total: usize) -> Vec<String> {
    let mut keys = probe_assets_order(row);
    let embeds = keys.len();
    while keys.len() < total {
        keys.push(format!("pad_{}", keys.len()));
    }
    let mut out = Vec::new();
    for i in symbol_class_order(&keys) {
        if i < embeds {
            out.push(keys[i].clone());
        }
    }
    out
}

/// CSS-embed probe rows: class names in generated-var order, then
/// per-unit `Assets` order and the final frame `SymbolClass`
/// relative order. Every level is input order (the reference's
/// `HashMap` walks were incidental; names bind by string), so a
/// permuted input permutes the output with membership preserved,
/// at any frame total (12/12/13 rows included).
#[test]
fn css_embed_order_is_input_order() {
    let orig = [
        "_class_embed_css_a_png_1520076121_655746790",
        "_class_embed_css_b_jpg_1520993938_650895667",
        "_class_embed_css_c_gif_1521914358_644991495",
    ];
    let ren = [
        "_class_embed_css_x_png_1541317104_694819345",
        "_class_embed_css_y_jpg_1542234921_687866902",
        "_class_embed_css_z_gif_1543155341_683018506",
    ];
    let four = [
        orig[0],
        orig[1],
        orig[2],
        "_class_embed_css_d_png_1522846684_640134237",
    ];
    // Generated-var (level-0 walk) inputs for declaration order a,b,c / x,y,z / a,b,c,d.
    let orig_in = [orig[1], orig[0], orig[2]];
    let ren_in = [ren[1], ren[2], ren[0]];
    let four_in = [orig[1], orig[0], four[3], orig[2]];
    // Phase-out: per-unit Assets and frame SymbolClass orders are
    // insertion order through every level, so the relative embed
    // order is the input order verbatim.
    assert_eq!(probe_assets_order(&orig_in), probe_names(&orig_in));
    assert_eq!(probe_assets_order(&ren_in), probe_names(&ren_in));
    assert_eq!(probe_assets_order(&four_in), probe_names(&four_in));
    assert_eq!(probe_frame_order(&orig_in, 12), probe_names(&orig_in));
    assert_eq!(probe_frame_order(&ren_in, 12), probe_names(&ren_in));
    assert_eq!(probe_frame_order(&four_in, 13), probe_names(&four_in));
    // Negative: dropping an embed drops exactly it (membership is
    // not order-invariant under removal).
    let dropped = [orig_in[0], orig_in[2]];
    assert_eq!(probe_assets_order(&dropped), probe_names(&dropped));
    assert_ne!(
        probe_assets_order(&orig_in).len(),
        probe_assets_order(&dropped).len()
    );
}

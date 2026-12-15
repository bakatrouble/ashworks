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
                // Membership, not entry order.
                let names: Vec<&[u8]> = links.iter().map(|l| l.class_name.as_bytes()).collect();
                assert_eq!(names.len(), 2, "{names:?}");
                assert!(
                    names.contains(&b"assets.Scale9Icon".as_slice()),
                    "{names:?}"
                );
                assert!(names.contains(&b"Main".as_slice()), "{names:?}");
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
    let sounds: Vec<&swf::Tag<'_>> = movie
        .tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineSound(_)))
        .collect();
    assert_eq!(sounds.len(), 1, "exactly one sound define");
    // Retained exact payload: DefineSound data is [skip u16][MP3 frames]
    // per SWF format; sample count derives from the frame headers.
    match sounds[0] {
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
    // Layout that matters: shape defined before its sprite (define-
    // before-use), sprite shell holds only the placement of that shape.
    let shape_pos = movie
        .tags
        .iter()
        .position(|t| matches!(t, swf::Tag::DefineShape(_)))
        .expect("DefineShape present");
    let swf::Tag::DefineShape(shape) = &movie.tags[shape_pos] else {
        panic!("expected DefineShape");
    };
    let sprite_pos = movie
        .tags
        .iter()
        .position(|t| matches!(t, swf::Tag::DefineSprite(_)))
        .expect("DefineSprite present");
    assert!(shape_pos < sprite_pos, "shape must precede its sprite");
    let swf::Tag::DefineSprite(sprite) = &movie.tags[sprite_pos] else {
        panic!("expected DefineSprite");
    };
    assert_ne!(sprite.id, shape.id);
    assert_eq!(sprite.num_frames, 0);
    assert!(
        sprite
            .tags
            .iter()
            .all(|t| matches!(t, swf::Tag::PlaceObject(_))),
        "sprite holds only placements"
    );
    let placed: Vec<u16> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => match p.action {
                swf::PlaceObjectAction::Place(id) => Some(id),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(placed, vec![shape.id], "sprite places the defined shape");
}

#[test]
fn binary_asset_emits_definebinarydata() {
    let payload = b"<config><locale>en_US</locale></config>".to_vec();
    let asset = EmbedAsset::new("assets.Config", AssetKind::Binary, payload.clone());
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineBinaryData".to_string()));
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let datas: Vec<&swf::Tag<'_>> = movie
        .tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineBinaryData(_)))
        .collect();
    assert_eq!(datas.len(), 1, "exactly one binary define");
    // Retained exact payload: embed bytes are the DefineBinaryData
    // payload verbatim (SWF format passthrough for embedded data).
    match datas[0] {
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
    // Decode-back, not byte identity: re-encoded stream parses to the
    // same tag sequence (writer encoding choices are not pinned here).
    let buf = swf::decompress_swf(&mem.reencoded[..]).unwrap();
    let re_movie = swf::parse_swf(&buf).unwrap();
    let re_names: Vec<String> = re_movie
        .tags
        .iter()
        .map(flex_swf::roundtrip::tag_name)
        .collect();
    assert_eq!(re_names, mem.tag_names);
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
    // Membership + id join, not SymbolClass entry order: each embed
    // name binds its sequential character id (font 1, jpeg 2, mp3 3,
    // binary 4 — DefineFontName takes no character id), root is 0.
    let bind = |name: &[u8]| -> u16 {
        symbols
            .iter()
            .find(|l| l.class_name.as_bytes() == name)
            .unwrap_or_else(|| panic!("missing symbol {name:?}"))
            .id
    };
    assert_eq!(bind(b"assets.MyFont"), 1);
    assert_eq!(bind(b"assets.Logo"), 2);
    assert_eq!(bind(b"assets.Click"), 3);
    assert_eq!(bind(b"assets.Config"), 4);
    assert_eq!(bind(b"Main"), 0);
    let mut sorted_names: Vec<&[u8]> = symbols.iter().map(|l| l.class_name.as_bytes()).collect();
    sorted_names.sort_unstable();
    assert_eq!(
        sorted_names,
        [
            b"Main".as_slice(),
            b"assets.Click".as_slice(),
            b"assets.Config".as_slice(),
            b"assets.Logo".as_slice(),
            b"assets.MyFont".as_slice()
        ]
    );
}

fn probe_names(row: &[&str]) -> Vec<String> {
    row.iter().map(std::string::ToString::to_string).collect()
}

/// Per-unit Assets order via `css_embed_asset_order`.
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

/// CSS-embed order helpers must return each name exactly once and
/// deterministically — the concrete walk order is an internal
/// emission choice (SymbolClass lookup is by id), not a contract.
/// Rows use plain class names; frame totals 12/12/13 keep the padded
/// frame-walk shape exercised.
#[test]
fn css_embed_orders_are_deterministic_permutations() {
    let assert_permutation = |input: &[&str], got: &[String], what: &str| {
        let mut want = probe_names(input);
        want.sort_unstable();
        let mut sorted = got.to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, want, "{what} must contain each name once");
        assert_eq!(got.len(), input.len(), "{what} length");
    };
    let rows: Vec<Vec<&str>> = vec![
        vec!["b_jpg", "a_png", "c_gif"],
        vec!["y_jpg", "z_gif", "x_png"],
        vec!["b_jpg", "a_png", "d_png", "c_gif"],
    ];
    for row in &rows {
        let assets = probe_assets_order(row);
        assert_permutation(row, &assets, "assets order");
        assert_eq!(
            assets,
            probe_assets_order(row),
            "assets order deterministic"
        );
        for total in [12_usize, 13] {
            let frame = probe_frame_order(row, total);
            assert_permutation(row, &frame, "frame order");
            assert_eq!(frame, probe_frame_order(row, total), "frame deterministic");
        }
    }
    // Negative control is inherent above: dropping/duplicating a name
    // breaks the sorted-equality permutation check.
}

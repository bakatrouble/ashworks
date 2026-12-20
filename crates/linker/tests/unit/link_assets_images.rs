//! Image/font asset emission tests.
use crate::link_common::{link_one_asset, sdk_asset};
use flex_linker::link::{
    AssetKind, EmbedAsset, LinkConfig, LinkError, LinkUnit, link_with_assets, minimal_abc_bytes,
};
use std::collections::HashSet;
#[test]
fn font_asset_emits_definefont3_and_symbolclass() {
    let roboto = sdk_asset(
        "frameworks/projects/mobiletheme/src/spark/skins/android4/assets/fonts/Roboto-Regular.ttf",
    );
    let asset = EmbedAsset::new(
        "assets.MyFont",
        AssetKind::Font {
            face_index: 0,
            unicode_range: Some("U+0041-U+0043".to_string()),
            full_charset: false,
            define_font3: true,
            define_font4_passthrough: false,
            alias: None,
            declared_style: None,
        },
        roboto,
    );
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineFont2".to_string()));
    assert!(mem.tag_names.contains(&"DefineFontName".to_string()));
    assert!(mem.tag_names.contains(&"SymbolClass".to_string()));
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let mut saw_font = false;
    let mut saw_symbols = false;
    for tag in &movie.tags {
        match tag {
            swf::Tag::DefineFont2(font) => {
                assert_eq!(font.version, 3);
                // Subset scan includes always-present space (U+0020):
                // U+0041-U+0043 + space = 4 glyphs (font semantics).
                assert_eq!(font.glyphs.len(), 4, "U+0041-U+0043 subset + space");
                assert!(font.layout.is_some());
                saw_font = true;
            }
            swf::Tag::SymbolClass(links) => {
                // Membership, not entry order: root (id 0) + embed.
                let got: Vec<(u16, &[u8])> = links
                    .iter()
                    .map(|l| (l.id, l.class_name.as_bytes()))
                    .collect();
                assert_eq!(got.len(), 2, "root + one embed: {got:?}");
                assert!(got.contains(&(1, b"assets.MyFont".as_slice())), "{got:?}");
                assert!(got.contains(&(0, b"Main".as_slice())), "{got:?}");
                saw_symbols = true;
            }
            _ => {}
        }
    }
    assert!(saw_font && saw_symbols);
}

#[test]
fn jpeg_asset_emits_verbatim_definebitsjpeg2() {
    let raw = sdk_asset(
        "frameworks/projects/spark/asdoc/en_US/spark/components/examples/assets/logo.jpg",
    );
    let asset = EmbedAsset::new(
        "assets.Logo",
        AssetKind::Jpeg {
            scale9: None,
            smoothing: false,
        },
        raw.clone(),
    );
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineBitsJpeg2".to_string()));
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    // Retained exact payload: DefineBitsJpeg2 payload is the SWF image
    // format the player decodes — embed bytes pass through verbatim.
    let images: Vec<&swf::Tag<'_>> = movie
        .tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineBitsJpeg2 { .. }))
        .collect();
    assert_eq!(images.len(), 1, "exactly one jpeg define");
    match images[0] {
        swf::Tag::DefineBitsJpeg2 { id, jpeg_data } => {
            assert_eq!(*id, 1);
            assert_eq!(*jpeg_data, raw.as_slice(), "verbatim payload");
            // The symbol binding joins this id to the embed class.
            let bound = movie.tags.iter().any(|t| {
                matches!(t, swf::Tag::SymbolClass(links)
                    if links.iter().any(|l| l.id == *id && l.class_name.as_bytes() == b"assets.Logo"))
            });
            assert!(bound, "SymbolClass must bind the jpeg id to assets.Logo");
        }
        other => panic!("expected DefineBitsJpeg2, got {other:?}"),
    }
}

#[test]
fn png_asset_emits_definebitslossless2() {
    let raw = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    let asset = EmbedAsset::new(
        "assets.CalendarIcon",
        AssetKind::Png {
            compress: false,
            quality: None,
            scale9: None,
            smoothing: false,
        },
        raw,
    );
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineBitsLossless".to_string()));
    let buf = swf::decompress_swf(&bytes[..]).unwrap();
    let movie = swf::parse_swf(&buf).unwrap();
    let bit = movie.tags.iter().find_map(|t| match t {
        swf::Tag::DefineBitsLossless(bits) => Some(bits),
        _ => None,
    });
    let bits = bit.expect("DefineBitsLossless present");
    assert_eq!(bits.version, 2);
    assert_eq!((bits.width, bits.height), (23, 23));
}

#[test]
fn png_compressed_emits_definebitsjpeg3() {
    let raw = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    let asset = EmbedAsset::new(
        "assets.CalendarIcon",
        AssetKind::Png {
            compress: true,
            quality: Some(80),
            scale9: None,
            smoothing: false,
        },
        raw,
    );
    let (bytes, mem) = link_one_asset(&asset);
    assert!(mem.tag_names.contains(&"DefineBitsJpeg3".to_string()));
    // quality without compression is a link-time AssetError.
    let raw2 = sdk_asset("frameworks/projects/framework/assets/CalendarIcon.png");
    let bad = EmbedAsset::new(
        "assets.Bad",
        AssetKind::Png {
            compress: false,
            quality: Some(80),
            scale9: None,
            smoothing: false,
        },
        raw2,
    );
    let units = vec![LinkUnit::new("Main", &["Main"], minimal_abc_bytes(), true)];
    assert!(matches!(
        link_with_assets(
            &units,
            &LinkConfig::default(),
            None,
            &HashSet::new(),
            None,
            std::slice::from_ref(&bad)
        ),
        Err(LinkError::Asset(_))
    ));
    let _ = bytes;
}

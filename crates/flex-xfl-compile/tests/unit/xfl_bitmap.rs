//! Bitmap-instance resolver tests: sources resolve through
//! `Lowerer::new_with_resolver` / package paths; misses gate.

use super::xfl::{frame_with, instance_element, layer_with, symbol_with, timeline_with};
use flate2::read::ZlibDecoder;
use flex_xfl::{Matrix2d, MediaItem, MediaKind};
use std::io::Read as _;

fn media_item(name: &str, compression_type: Option<&str>, quality: Option<f64>) -> MediaItem {
    MediaItem {
        kind: MediaKind::Bitmap,
        name: Some(name.to_string()),
        href: Some(name.to_string()),
        compression_type: compression_type.map(str::to_string),
        quality,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn img_resolver() -> flex_xfl_compile::FileResolver<'static> {
    Box::new(|name| (name == "img.png").then(|| PNG_2X2.to_vec()))
}

// 2x2 RGBA PNG (red/green opaque, blue opaque, white 50% alpha).
const PNG_2X2: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 12,
    129, 52, 8, 52, 0, 0, 73, 73, 9, 120, 40, 160, 219, 119, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
    96, 130,
];

fn bitmap_symbol() -> flex_xfl::SymbolItem {
    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = flex_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = None;
    el.bitmap_item_ref = Some("img.png".to_string());
    el.name = None;
    el.color = None;
    symbol_with(
        "Pic",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )]),
    )
}

#[test]
fn blended_bitmap_instance_places_po3() {
    // Bitmap placements share the sprite PlaceObject route, so
    // an authored blendMode emits PO3 (byte 3 for multiply)
    // instead of gating the timeline.
    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = flex_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = None;
    el.bitmap_item_ref = Some("img.png".to_string());
    el.name = None;
    el.color = None;
    el.raw_attrs
        .insert("blendMode".to_string(), "multiply".to_string());
    let symbol = symbol_with(
        "PicBlend",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(img_resolver()));
    let sprite_id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("sprite");
    let places: Vec<&swf::PlaceObject<'_>> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => Some(p.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].version, 3);
    assert_eq!(places[0].blend_mode, Some(swf::BlendMode::Multiply));
    assert_eq!(places[0].blend_mode.map(|b| b as u8), Some(3u8));
}

#[test]
fn cached_bitmap_instance_places_po3() {
    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = flex_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = None;
    el.bitmap_item_ref = Some("img.png".to_string());
    el.name = None;
    el.color = None;
    el.raw_attrs
        .insert("cacheAsBitmap".to_string(), "true".to_string());
    let symbol = symbol_with(
        "PicCache",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(img_resolver()));
    let sprite_id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("sprite");
    let places: Vec<&swf::PlaceObject<'_>> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => Some(p.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].version, 3);
    assert_eq!(places[0].is_bitmap_cached, Some(true));
}

fn bitmap_tag(lowerer: &flex_xfl_compile::Lowerer<'_>) -> (u16, u16, u16, bool) {
    for tag in lowerer.defs() {
        if let swf::Tag::DefineBitsLossless(b) = tag {
            return (b.id, b.width, b.height, b.version == 2);
        }
    }
    panic!("no DefineBitsLossless char");
}

#[test]
fn resolver_lowers_bitmap_instance() {
    let symbols = vec![bitmap_symbol()];
    let resolver: flex_xfl_compile::FileResolver<'_> =
        Box::new(|name| (name == "img.png").then(|| PNG_2X2.to_vec()));
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(resolver));
    let sprite_id = lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    let (bitmap_id, width, height, version2) = bitmap_tag(&lowerer);
    assert_eq!((width, height), (2, 2));
    assert!(version2);
    // Placement references the bitmap char.
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("sprite");
    assert!(sprite.tags.iter().any(|t| matches!(
        t,
        swf::Tag::PlaceObject(p) if p.action == swf::PlaceObjectAction::Place(bitmap_id)
    )));
}

#[test]
fn jpeg_media_choice_emits_jpeg3() {
    let symbols = vec![bitmap_symbol()];
    let media = vec![media_item("img.png", Some("jpeg"), Some(50.0))];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(img_resolver()))
        .with_bitmap_media(&media);
    lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    let bits = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineBitsJpeg3(b) => Some(b),
            _ => None,
        })
        .expect("DefineBitsJpeg3 char");
    assert_eq!(bits.version, 3);
    assert_eq!(&bits.data[..2], &[0xFF, 0xD8], "JPEG SOI");
    // JPEG segment decodes to the source 2x2 dimensions.
    let dims = image::ImageReader::new(std::io::Cursor::new(bits.data))
        .with_guessed_format()
        .expect("jpeg format")
        .into_dimensions()
        .expect("jpeg dims");
    assert_eq!(dims, (2, 2));
    let mut alpha = Vec::new();
    ZlibDecoder::new(bits.alpha_data)
        .read_to_end(&mut alpha)
        .expect("alpha inflates");
    assert_eq!(alpha, vec![255, 255, 255, 128]);
    assert!(
        !lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsLossless(_)))
    );
}

#[test]
fn lossless_media_choice_stays_lossless() {
    let symbols = vec![bitmap_symbol()];
    // Corpus shape: originalCompressionType=lossless, quality=50.
    let media = vec![media_item("img.png", Some("lossless"), Some(50.0))];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(img_resolver()))
        .with_bitmap_media(&media);
    lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    let (_id, width, height, version2) = bitmap_tag(&lowerer);
    assert_eq!((width, height), (2, 2));
    assert!(version2);
    assert!(
        !lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsJpeg3(_)))
    );
}

#[test]
fn library_item_name_fallback_lowers_bitmap() {
    // Corpus instances carry only libraryItemName; fallback
    // resolves through the same package-relative source name.
    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = flex_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = Some("img.png".to_string());
    el.bitmap_item_ref = None;
    el.name = None;
    el.color = None;
    let symbols = vec![symbol_with(
        "Pic",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )]),
    )];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(img_resolver()));
    lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    let (_id, width, height, version2) = bitmap_tag(&lowerer);
    assert_eq!((width, height), (2, 2));
    assert!(version2);
}

#[test]
fn document_media_jpeg_choice_applies_in_package_path() {
    let dir = std::env::temp_dir().join(format!(
        "flex-media-bitmap-{}-{}",
        std::process::id(),
        "jpegdoc"
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("img.png"), PNG_2X2).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();

    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = flex_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = Some("img.png".to_string());
    el.bitmap_item_ref = None;
    let doc = flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![media_item("img.png", Some("jpg"), Some(80.0))],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )])],
    };
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("lowered");
    assert!(
        tags.iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsJpeg3(_)))
    );
    assert!(
        !tags
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsLossless(_)))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_resolver_or_missing_file_gates() {
    let symbols = vec![bitmap_symbol()];
    let mut plain = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(plain.symbol_sprite(&symbols[0]).is_none());

    let mut missing =
        flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(Box::new(|_| None)));
    assert!(missing.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn lower_document_with_package_resolves_bitmap() {
    let dir = std::env::temp_dir().join(format!(
        "flex-media-bitmap-{}-{}",
        std::process::id(),
        "with"
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("img.png"), PNG_2X2).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();

    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = flex_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = None;
    el.bitmap_item_ref = Some("img.png".to_string());
    let doc = flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )])],
    };
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package).expect("lowered");
    assert!(
        tags.iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsLossless(_)))
    );
    // Without the package resolver the same document gates.
    assert!(flex_xfl_compile::lower_document(&doc, &[]).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn name_form_reference_resolves_through_href() {
    // Regression: name-form reference (name != href) must read
    // the file through href, not the reference verbatim.
    let mut item = media_item("art/photo", Some("jpeg"), Some(70.0));
    item.href = Some("img.png".to_string());
    let mut el = instance_element("unused", Matrix2d::default());
    el.kind = flex_xfl::ElementKind::BitmapInstance;
    el.library_item_ref = Some("art/photo".to_string());
    el.bitmap_item_ref = None;
    el.name = None;
    el.color = None;
    let symbols = vec![symbol_with(
        "Pic",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![el], 0, None)],
        )]),
    )];
    let mut lowerer = flex_xfl_compile::Lowerer::new_with_resolver(&symbols, Some(img_resolver()))
        .with_bitmap_media(&[item]);
    lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    assert!(
        lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsJpeg3(_)))
    );
}

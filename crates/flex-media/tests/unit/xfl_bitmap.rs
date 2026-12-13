//! Bitmap-instance resolver tests: package-relative sources
//! resolve through `Lowerer::new_with_resolver` /
//! `lower_document_with_package` to `DefineBitsLossless` chars;
//! no resolver or a missing file gates exactly as before.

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

fn img_resolver() -> flex_media::FileResolver<'static> {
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

fn bitmap_tag(lowerer: &flex_media::Lowerer<'_>) -> (u16, u16, u16, bool) {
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
    let resolver: flex_media::FileResolver<'_> =
        Box::new(|name| (name == "img.png").then(|| PNG_2X2.to_vec()));
    let mut lowerer = flex_media::Lowerer::new_with_resolver(&symbols, Some(resolver));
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
    let mut lowerer = flex_media::Lowerer::new_with_resolver(&symbols, Some(img_resolver()))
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
    let mut lowerer = flex_media::Lowerer::new_with_resolver(&symbols, Some(img_resolver()))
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
    // Corpus instances carry only libraryItemName (no
    // bitmapItemRef); the fallback resolves through the same
    // package-relative source name.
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
    let mut lowerer = flex_media::Lowerer::new_with_resolver(&symbols, Some(img_resolver()));
    lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    let (_id, width, height, version2) = bitmap_tag(&lowerer);
    assert_eq!((width, height), (2, 2));
    assert!(version2);
}

#[test]
fn document_media_jpeg_choice_applies_in_package_path() {
    let dir = std::env::temp_dir().join(format!(
        "flex-media-bitmap-test-{}-{}",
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
    let tags = flex_media::lower_document_with_package(&doc, &[], &package).expect("lowered");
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
    let mut plain = flex_media::Lowerer::new(&symbols);
    assert!(plain.symbol_sprite(&symbols[0]).is_none());

    let mut missing = flex_media::Lowerer::new_with_resolver(&symbols, Some(Box::new(|_| None)));
    assert!(missing.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn lower_document_with_package_resolves_bitmap() {
    let dir = std::env::temp_dir().join(format!(
        "flex-media-bitmap-test-{}-{}",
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
    let tags = flex_media::lower_document_with_package(&doc, &[], &package).expect("lowered");
    assert!(
        tags.iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsLossless(_)))
    );
    // Without the package resolver the same document gates.
    assert!(flex_media::lower_document(&doc, &[]).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn name_form_reference_resolves_through_href() {
    // Regression: an instance referencing a bitmap item by NAME
    // when name != href must read the file through href (the
    // choice registration keys by both, but file resolution
    // previously used the reference verbatim and gated).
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
    let mut lowerer = flex_media::Lowerer::new_with_resolver(&symbols, Some(img_resolver()))
        .with_bitmap_media(&[item]);
    lowerer.symbol_sprite(&symbols[0]).expect("lowered");
    assert!(
        lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineBitsJpeg3(_)))
    );
}

#[test]
fn package_path_jpeg_and_lossless_end_to_end() {
    // Real package path: DOMDocument.xml media (jpeg item +
    // lossless control) parse -> register -> emit, both
    // instance reference forms (libraryItemName / bitmapItemRef).
    let dir = std::env::temp_dir().join(format!(
        "flex-media-bitmap-test-{}-{}",
        std::process::id(),
        "pkgjpeg"
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("photo.png"), PNG_2X2).unwrap();
    std::fs::write(dir.join("flat.png"), PNG_2X2).unwrap();
    let doc_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<DOMDocument xmlns="http://ns.adobe.com/xfl/2008/2008">
 <media>
  <DOMBitmapItem name="photo.png" href="photo.png" compressionType="jpeg" quality="50"/>
  <DOMBitmapItem name="flat.png" href="flat.png" originalCompressionType="lossless" quality="50"/>
 </media>
 <timelines><DOMTimeline name="Main Timeline"><layers>
  <DOMLayer name="L1"><frames><DOMFrame index="0" duration="1"><elements>
   <DOMBitmapInstance libraryItemName="photo.png"/>
  </elements></DOMFrame></frames></DOMLayer>
  <DOMLayer name="L2"><frames><DOMFrame index="0" duration="1"><elements>
   <DOMBitmapInstance bitmapItemRef="flat.png"/>
  </elements></DOMFrame></frames></DOMLayer>
 </layers></DOMTimeline></timelines>
</DOMDocument>"#;
    std::fs::write(dir.join("DOMDocument.xml"), doc_xml).unwrap();
    let package = flex_xfl::XflPackage::open(&dir).unwrap();
    let doc = package.parse_document().unwrap();
    let tags = flex_media::lower_document_with_package(&doc, &[], &package).expect("lowered");
    let jpeg3 = tags.iter().find_map(|t| match t {
        swf::Tag::DefineBitsJpeg3(b) => Some(b),
        _ => None,
    });
    let jpeg3 = jpeg3.expect("DefineBitsJpeg3 for jpeg item");
    assert_eq!(jpeg3.version, 3);
    assert_eq!(jpeg3.deblocking, swf::Fixed8::ZERO);
    assert_eq!(&jpeg3.data[..2], &[0xFF, 0xD8], "JPEG SOI");
    // Lossless control byte-identical to the direct transcode.
    let asset = flex_media::transcode_png(PNG_2X2).unwrap();
    let expect = flex_media::zlib_compress_best(&asset.argb);
    let lossless = tags.iter().find_map(|t| match t {
        swf::Tag::DefineBitsLossless(b) => Some(b),
        _ => None,
    });
    let lossless = lossless.expect("DefineBitsLossless for control");
    assert_eq!(lossless.version, 2);
    assert_eq!(lossless.format, swf::BitmapFormat::Rgb32);
    assert_eq!((lossless.width, lossless.height), (2, 2));
    assert_eq!(lossless.data, expect.as_slice());
    let _ = std::fs::remove_dir_all(&dir);
}

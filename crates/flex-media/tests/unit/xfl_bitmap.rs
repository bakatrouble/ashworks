//! Bitmap-instance resolver tests: package-relative sources
//! resolve through `Lowerer::new_with_resolver` /
//! `lower_document_with_package` to `DefineBitsLossless` chars;
//! no resolver or a missing file gates exactly as before.

use super::xfl::{frame_with, instance_element, layer_with, symbol_with, timeline_with};
use flex_xfl::Matrix2d;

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

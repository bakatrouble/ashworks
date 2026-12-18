//! Unit tests for `flex_media::swf_symbol` (public API only).
use flex_media::swf_symbol::*;
fn assets_swf() -> Option<Vec<u8>> {
    let rel = "frameworks/projects/framework/assets/Assets.swf";
    let mut candidates = Vec::new();
    if let Some(home) = golden_harness::reference_sdk::reference_sdk_home() {
        candidates.push(home.join(rel));
    }
    candidates.push(golden_harness::corpus::sdk_src_dir().join(rel));
    candidates.iter().find_map(|p| std::fs::read(p).ok())
}

#[test]
fn busy_cursor_closure_matches_blessed_shape() {
    let Some(bytes) = assets_swf() else {
        golden_harness::reference_sdk::log_reference_skip("flex-media swf_symbol: Assets.swf");
        return;
    };
    let source = SymbolSource::load(&bytes).expect("load");
    let got = extract_symbol_tags(&source, "mx.skins.cursor.BusyCursor", 1).expect("extract");
    // Reference closure: 4 shapes + 9 sprites = 13 tags, top id 13.
    assert_eq!(got.tags.len(), 13);
    assert_eq!(got.top_id, 13);
    assert_eq!(got.source_id, 335);
    let shapes = got
        .tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineShape(_)))
        .count();
    let sprites = got
        .tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineSprite(_)))
        .count();
    assert_eq!((shapes, sprites), (4, 9));
    // Shapes keep their version + fill models (verbatim art).
    for tag in &got.tags {
        if let swf::Tag::DefineShape(shape) = tag {
            assert_eq!(shape.version, 4);
        }
    }
}

#[test]
fn broken_image_closure_carries_bits() {
    let Some(bytes) = assets_swf() else {
        golden_harness::reference_sdk::log_reference_skip("flex-media swf_symbol: Assets.swf");
        return;
    };
    let source = SymbolSource::load(&bytes).expect("load");
    let got = extract_symbol_tags(&source, "__brokenImage", 51).expect("extract");
    assert_eq!(got.top_id, 53);
    assert!(got.tags.iter().any(|t| matches!(
        t,
        swf::Tag::DefineBitsLossless(b) if b.width == 14 && b.height == 16
    )));
}

#[test]
fn missing_symbol_is_an_error() {
    let Some(bytes) = assets_swf() else {
        golden_harness::reference_sdk::log_reference_skip("flex-media swf_symbol: Assets.swf");
        return;
    };
    let source = SymbolSource::load(&bytes).expect("load");
    assert!(extract_symbol_tags(&source, "no.such.Symbol", 1).is_err());
}

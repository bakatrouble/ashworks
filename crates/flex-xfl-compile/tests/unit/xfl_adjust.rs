//! AdjustColorFilter lowering tests (FLEX-64 follow-up
//! 29): brightness/contrast/saturation/hue integers map to
//! a color matrix via FFDec's ColorMatrixConvertor formula
//! (Hue*Saturation*Contrast*Brightness, 101-entry contrast
//! table). Expectations hand-derived from that formula;
//! matrix comparison tolerance absorbs f32 quantization.

use super::xfl_text::{symbol_with_text, text_element};

fn entry(kind: flex_xfl::FilterKind) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn adjust_entry(data: flex_xfl::AdjustColorData) -> flex_xfl::FilterEntry {
    entry(flex_xfl::FilterKind::AdjustColor(data))
}

fn placed_matrix(symbols: &[flex_xfl::SymbolItem]) -> [f32; 20] {
    let mut lowerer = flex_xfl_compile::Lowerer::new(symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let sprite = lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineSprite(s) => Some(s),
            _ => None,
        })
        .max_by_key(|s| s.tags.len())
        .expect("sprite");
    let place = sprite
        .tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::PlaceObject(p) => Some(p.as_ref()),
            _ => None,
        })
        .expect("placement");
    let filters = place.filters.clone().expect("filters present");
    let swf::Filter::ColorMatrixFilter(cm) = &filters[0] else {
        panic!("expected color matrix filter");
    };
    cm.matrix
}

fn text_with_filters(filters: Vec<flex_xfl::FilterEntry>) -> Vec<flex_xfl::SymbolItem> {
    let mut element = text_element(true, "", "_sans", 45.8, 15.9);
    element.filters = filters;
    vec![symbol_with_text("Stats", element)]
}

fn assert_matrix(got: [f32; 20], want: [f64; 20]) {
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert!(
            (f64::from(*g) - w).abs() < 0.002,
            "matrix[{i}]={g} want {w}"
        );
    }
}

const IDENTITY: [f64; 20] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    0.0,
];

#[test]
fn adjust_color_neutral_is_identity() {
    // All attrs absent = neutral (0/0/0/0) -> identity.
    let symbols = text_with_filters(vec![adjust_entry(flex_xfl::AdjustColorData::default())]);
    assert_matrix(placed_matrix(&symbols), IDENTITY);
}

#[test]
fn adjust_color_single_parameters() {
    // Brightness 50: RGB offset column +50 (0..255 space).
    let symbols = text_with_filters(vec![adjust_entry(flex_xfl::AdjustColorData {
        brightness: Some(50.0),
        ..flex_xfl::AdjustColorData::default()
    })]);
    let mut want = IDENTITY;
    want[4] = 50.0;
    want[9] = 50.0;
    want[14] = 50.0;
    assert_matrix(placed_matrix(&symbols), want);

    // Contrast 50: table[50]=1.0 -> c=2, t=0.5*(1-2)*127=-63.5.
    let symbols = text_with_filters(vec![adjust_entry(flex_xfl::AdjustColorData {
        contrast: Some(50.0),
        ..flex_xfl::AdjustColorData::default()
    })]);
    assert_matrix(
        placed_matrix(&symbols),
        [
            2.0, 0.0, 0.0, 0.0, -63.5, 0.0, 2.0, 0.0, 0.0, -63.5, 0.0, 0.0, 2.0, 0.0, -63.5, 0.0,
            0.0, 0.0, 1.0, 0.0,
        ],
    );

    // Saturation 100: s=4, luma (0.3086, 0.6094, 0.0820).
    let symbols = text_with_filters(vec![adjust_entry(flex_xfl::AdjustColorData {
        saturation: Some(100.0),
        ..flex_xfl::AdjustColorData::default()
    })]);
    assert_matrix(
        placed_matrix(&symbols),
        [
            3.0742, -1.8282, -0.246, 0.0, 0.0, -0.9258, 2.1718, -0.246, 0.0, 0.0, -0.9258, -1.8282,
            3.754, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
        ],
    );

    // Hue 90deg: cos=0, sin=1 (FFDec luma-hue rows).
    let symbols = text_with_filters(vec![adjust_entry(flex_xfl::AdjustColorData {
        hue: Some(90.0),
        ..flex_xfl::AdjustColorData::default()
    })]);
    assert_matrix(
        placed_matrix(&symbols),
        [
            0.0, 0.0, 1.0, 0.0, 0.0, 0.356, 0.855, -0.211, 0.0, 0.0, -0.574, 1.43, 0.144, 0.0, 0.0,
            0.0, 0.0, 0.0, 1.0, 0.0,
        ],
    );
}

#[test]
fn adjust_color_malformed_and_clamped_follow_precedent() {
    // Malformed numerics parse to None at the flex-xfl layer
    // (shared parse precedent) -> neutral channel. Out-of-range
    // authored values clamp per FFDec setters (brightness 250
    // -> 100 offset).
    let symbols = text_with_filters(vec![adjust_entry(flex_xfl::AdjustColorData {
        brightness: Some(250.0),
        ..flex_xfl::AdjustColorData::default()
    })]);
    let m = placed_matrix(&symbols);
    assert!((f64::from(m[4]) - 100.0).abs() < 0.002, "offset={}", m[4]);
    assert!((f64::from(m[0]) - 1.0).abs() < 0.002);
}

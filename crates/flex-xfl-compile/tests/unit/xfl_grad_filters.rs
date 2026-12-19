//! GradientBevel/GradientGlow lowering tests (FLEX-64
//! follow-up 28): one shared SWF GradientFilter record for
//! both kinds (FFDec export attr tables identical; passes
//! 4-bit). Defaults as bevel (blur 5, angle 45, distance
//! 5, strength 1, quality 1, type absent = inner).
//! Color-count bound is the SWF writer's u8 count (255);
//! empty or malformed entries gate loudly.

use super::xfl_text::{symbol_with_text, text_element};

fn entry(kind: flex_xfl::FilterKind) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn gent(hex: &str, alpha: Option<f64>, ratio: Option<f64>) -> flex_xfl::GradientEntryData {
    flex_xfl::GradientEntryData {
        color: Some(hex.to_string()),
        alpha,
        ratio,
    }
}

fn grad_data(entries: Vec<flex_xfl::GradientEntryData>) -> flex_xfl::GradientFilterData {
    flex_xfl::GradientFilterData {
        entries,
        ..flex_xfl::GradientFilterData::default()
    }
}

fn placed_filters(symbols: &[flex_xfl::SymbolItem]) -> Vec<swf::Filter> {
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
    place.filters.clone().expect("filters present")
}

fn text_with_filters(filters: Vec<flex_xfl::FilterEntry>) -> Vec<flex_xfl::SymbolItem> {
    let mut element = text_element(true, "", "_sans", 45.8, 15.9);
    element.filters = filters;
    vec![symbol_with_text("Stats", element)]
}

#[test]
fn gradient_bevel_defaults_encode() {
    // Absent attrs: blur 5/5, angle 45deg (raw 51471),
    // distance 5, strength 1 (raw 256), 1 pass + composite
    // + inner (type absent). Entries as authored.
    let symbols = text_with_filters(vec![entry(flex_xfl::FilterKind::GradientBevel(grad_data(
        vec![
            gent("#FFFFFF", None, Some(0.0)),
            gent("#000000", None, Some(1.0)),
        ],
    )))]);
    let filters = placed_filters(&symbols);
    let swf::Filter::GradientBevelFilter(g) = &filters[0] else {
        panic!("expected gradient bevel");
    };
    assert_eq!((g.blur_x.get(), g.blur_y.get()), (5 << 16, 5 << 16));
    assert_eq!(g.angle.get(), 51_471);
    assert_eq!(g.distance.get(), 5 << 16);
    assert_eq!(g.strength.get(), 256);
    assert_eq!(
        g.flags,
        swf::GradientFilterFlags::from_passes(1)
            | swf::GradientFilterFlags::COMPOSITE_SOURCE
            | swf::GradientFilterFlags::INNER_SHADOW
    );
    assert_eq!(g.colors.len(), 2);
    assert_eq!(
        (g.colors[0].ratio, g.colors[0].color.r, g.colors[0].color.a),
        (0, 255, 255)
    );
    assert_eq!(
        (g.colors[1].ratio, g.colors[1].color.r, g.colors[1].color.a),
        (255, 0, 255)
    );
}

#[test]
fn gradient_glow_authored_values_encode() {
    // type=full (onTop, no inner), knockout; entry ratios:
    // 0.25 -> byte 64, absent -> 0. Alpha 0.5 -> 128.
    let mut data = grad_data(vec![
        gent("#FF0000", Some(0.5), Some(0.25)),
        gent("#0000FF", None, None),
    ]);
    data.blur_x = Some(3.0);
    data.blur_y = Some(4.0);
    data.angle = Some(90.0);
    data.distance = Some(2.5);
    data.strength = Some(1.15);
    data.quality = Some(2.0);
    data.knockout = true;
    data.bevel_type = Some("full".to_string());
    let symbols = text_with_filters(vec![entry(flex_xfl::FilterKind::GradientGlow(data))]);
    let filters = placed_filters(&symbols);
    let swf::Filter::GradientGlowFilter(g) = &filters[0] else {
        panic!("expected gradient glow");
    };
    assert_eq!((g.blur_x.get(), g.blur_y.get()), (3 << 16, 4 << 16));
    assert_eq!(g.angle.get(), 102_943);
    assert_eq!(g.distance.get(), 2 << 16 | 32_768);
    assert_eq!(g.strength.get(), 294);
    assert_eq!(
        g.flags,
        swf::GradientFilterFlags::from_passes(2)
            | swf::GradientFilterFlags::COMPOSITE_SOURCE
            | swf::GradientFilterFlags::ON_TOP
            | swf::GradientFilterFlags::KNOCKOUT
    );
    assert_eq!(
        (g.colors[0].ratio, g.colors[0].color.r, g.colors[0].color.a),
        (64, 255, 128)
    );
    assert_eq!(
        (g.colors[1].ratio, g.colors[1].color.b, g.colors[1].color.a),
        (0, 255, 255)
    );
}

#[test]
fn gradient_filter_gates_and_mixed_order() {
    // Order preserved across kinds.
    let symbols = text_with_filters(vec![
        entry(flex_xfl::FilterKind::GradientGlow(grad_data(vec![gent(
            "#FF0000",
            None,
            Some(0.0),
        )]))),
        entry(flex_xfl::FilterKind::Bevel(flex_xfl::BevelData::default())),
        entry(flex_xfl::FilterKind::GradientBevel(grad_data(vec![gent(
            "#000000",
            None,
            Some(1.0),
        )]))),
    ]);
    let filters = placed_filters(&symbols);
    assert!(matches!(filters[0], swf::Filter::GradientGlowFilter(_)));
    assert!(matches!(filters[1], swf::Filter::BevelFilter(_)));
    assert!(matches!(filters[2], swf::Filter::GradientBevelFilter(_)));

    // Empty entry list gates.
    let empty = text_with_filters(vec![entry(flex_xfl::FilterKind::GradientGlow(grad_data(
        vec![],
    )))]);
    // Malformed entry color gates.
    let malformed = text_with_filters(vec![entry(flex_xfl::FilterKind::GradientBevel(grad_data(
        vec![gent("banana", None, Some(0.0))],
    )))]);
    // Unknown type gates.
    let mut bad_type = grad_data(vec![gent("#FF0000", None, Some(0.0))]);
    bad_type.bevel_type = Some("sideways".to_string());
    let bad_type = text_with_filters(vec![entry(flex_xfl::FilterKind::GradientGlow(bad_type))]);
    // Count overflow (>255 colors) gates.
    let overflow = text_with_filters(vec![entry(flex_xfl::FilterKind::GradientBevel(grad_data(
        vec![gent("#FF0000", None, Some(0.0)); 256],
    )))]);
    for symbols in [empty, malformed, bad_type, overflow] {
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

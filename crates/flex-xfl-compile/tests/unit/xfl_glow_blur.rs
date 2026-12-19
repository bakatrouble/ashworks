//! Glow/Blur filter lowering tests (FLEX-64 follow-up 26):
//! typed parse from FFDec's XFL mapping; absent-attr defaults
//! are Animate's paired-export ones (blur 5, quality 1,
//! strength 1, glow color red — fileformats.org schema /
//! fla-viewer reader / Phoenix parser defaults converge).
//! Malformed glow color gates loudly (DropShadow's
//! swallow-to-black retained only for drop shadow).

use super::xfl_text::{symbol_with_text, text_element};

fn filter_entry(kind: flex_xfl::FilterKind) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn glow_entry(data: flex_xfl::GlowData) -> flex_xfl::FilterEntry {
    filter_entry(flex_xfl::FilterKind::Glow(data))
}

fn blur_entry(data: flex_xfl::BlurData) -> flex_xfl::FilterEntry {
    filter_entry(flex_xfl::FilterKind::Blur(data))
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
fn glow_filter_defaults_encode() {
    // Absent attrs: red opaque (Animate paired default),
    // blur 5/5 px, strength 1 (Fixed8 raw 256), 1 pass +
    // composite source, no inner/knockout.
    let symbols = text_with_filters(vec![glow_entry(flex_xfl::GlowData::default())]);
    let filters = placed_filters(&symbols);
    let swf::Filter::GlowFilter(g) = &filters[0] else {
        panic!("expected glow filter");
    };
    assert_eq!(
        g.color,
        swf::Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        }
    );
    assert_eq!(g.blur_x.get(), 5 << 16);
    assert_eq!(g.blur_y.get(), 5 << 16);
    assert_eq!(g.strength.get(), 256);
    assert_eq!(
        g.flags,
        swf::GlowFilterFlags::from_passes(1) | swf::GlowFilterFlags::COMPOSITE_SOURCE
    );
}

#[test]
fn glow_filter_authored_values_encode() {
    let symbols = text_with_filters(vec![glow_entry(flex_xfl::GlowData {
        blur_x: Some(3.0),
        blur_y: Some(4.0),
        strength: Some(1.15),
        quality: Some(2.0),
        inner: true,
        knockout: true,
        color: Some("#00FF00".to_string()),
        alpha: Some(0.5),
    })]);
    let filters = placed_filters(&symbols);
    let swf::Filter::GlowFilter(g) = &filters[0] else {
        panic!("expected glow filter");
    };
    assert_eq!(
        g.color,
        swf::Color {
            r: 0,
            g: 255,
            b: 0,
            a: 128
        }
    );
    assert_eq!((g.blur_x.get(), g.blur_y.get()), (3 << 16, 4 << 16));
    assert_eq!(g.strength.get(), 294);
    assert_eq!(
        g.flags,
        swf::GlowFilterFlags::from_passes(2)
            | swf::GlowFilterFlags::COMPOSITE_SOURCE
            | swf::GlowFilterFlags::INNER_GLOW
            | swf::GlowFilterFlags::KNOCKOUT
    );
}

#[test]
fn blur_filter_defaults_and_authored_encode() {
    let symbols = text_with_filters(vec![blur_entry(flex_xfl::BlurData::default())]);
    let filters = placed_filters(&symbols);
    let swf::Filter::BlurFilter(b) = &filters[0] else {
        panic!("expected blur filter");
    };
    assert_eq!((b.blur_x.get(), b.blur_y.get()), (5 << 16, 5 << 16));
    assert_eq!(b.flags, swf::BlurFilterFlags::from_passes(1));

    let symbols = text_with_filters(vec![blur_entry(flex_xfl::BlurData {
        blur_x: Some(2.0),
        blur_y: Some(8.0),
        quality: Some(3.0),
    })]);
    let filters = placed_filters(&symbols);
    let swf::Filter::BlurFilter(b) = &filters[0] else {
        panic!("expected blur filter");
    };
    assert_eq!((b.blur_x.get(), b.blur_y.get()), (2 << 16, 8 << 16));
    assert_eq!(b.flags, swf::BlurFilterFlags::from_passes(3));
}

#[test]
fn mixed_kinds_lower_in_order_and_malformed_glow_color_gates() {
    let symbols = text_with_filters(vec![
        filter_entry(flex_xfl::FilterKind::DropShadow(
            flex_xfl::DropShadowData::default(),
        )),
        glow_entry(flex_xfl::GlowData::default()),
        blur_entry(flex_xfl::BlurData::default()),
    ]);
    let filters = placed_filters(&symbols);
    assert_eq!(filters.len(), 3);
    assert!(matches!(filters[0], swf::Filter::DropShadowFilter(_)));
    assert!(matches!(filters[1], swf::Filter::GlowFilter(_)));
    assert!(matches!(filters[2], swf::Filter::BlurFilter(_)));

    let symbols = text_with_filters(vec![glow_entry(flex_xfl::GlowData {
        color: Some("banana".to_string()),
        ..flex_xfl::GlowData::default()
    })]);
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

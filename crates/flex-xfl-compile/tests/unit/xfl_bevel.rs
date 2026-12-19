//! BevelFilter lowering tests (FLEX-64 follow-up 27):
//! FFDec `convertFilter` attr table; defaults triangulated
//! from FFDec's BEVELFILTER record defaults + Phoenix's
//! Filter struct (blur 5, angle 45, distance 5, strength 1,
//! quality 1, highlight white, shadow black, type absent =
//! inner). SWF bevel passes is a 4-bit field (clamp 0..15);
//! `type` maps full->onTop, outer->neither, absent/inner->
//! inner shadow. Malformed colors and unknown types gate.

use super::xfl_text::{symbol_with_text, text_element};

fn entry(kind: flex_xfl::FilterKind) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn bevel_entry(data: flex_xfl::BevelData) -> flex_xfl::FilterEntry {
    entry(flex_xfl::FilterKind::Bevel(data))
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
fn bevel_filter_defaults_encode() {
    // Absent attrs: shadow black opaque, highlight white
    // opaque, blur 5/5, angle 45deg (raw 51471 like the
    // drop-shadow precedent), distance 5, strength 1
    // (raw 256), 1 pass + composite + inner (type absent).
    let symbols = text_with_filters(vec![bevel_entry(flex_xfl::BevelData::default())]);
    let filters = placed_filters(&symbols);
    let swf::Filter::BevelFilter(b) = &filters[0] else {
        panic!("expected bevel filter");
    };
    assert_eq!(
        b.shadow_color,
        swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        }
    );
    assert_eq!(
        b.highlight_color,
        swf::Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255
        }
    );
    assert_eq!((b.blur_x.get(), b.blur_y.get()), (5 << 16, 5 << 16));
    assert_eq!(b.angle.get(), 51_471);
    assert_eq!(b.distance.get(), 5 << 16);
    assert_eq!(b.strength.get(), 256);
    assert_eq!(
        b.flags,
        swf::BevelFilterFlags::from_passes(1)
            | swf::BevelFilterFlags::COMPOSITE_SOURCE
            | swf::BevelFilterFlags::INNER_SHADOW
    );
}

#[test]
fn bevel_filter_authored_values_encode() {
    // type=full: onTop, no inner. Angle 90deg raw 102943
    // (pi/2 truncated to Fixed16 like the 45deg precedent).
    let symbols = text_with_filters(vec![bevel_entry(flex_xfl::BevelData {
        blur_x: Some(3.0),
        blur_y: Some(4.0),
        angle: Some(90.0),
        distance: Some(2.5),
        strength: Some(1.15),
        quality: Some(2.0),
        knockout: true,
        bevel_type: Some("full".to_string()),
        highlight_color: Some("#00FF00".to_string()),
        highlight_alpha: Some(0.5),
        shadow_color: Some("#FF0000".to_string()),
        shadow_alpha: None,
    })]);
    let filters = placed_filters(&symbols);
    let swf::Filter::BevelFilter(b) = &filters[0] else {
        panic!("expected bevel filter");
    };
    assert_eq!(
        b.shadow_color,
        swf::Color {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        }
    );
    assert_eq!(
        b.highlight_color,
        swf::Color {
            r: 0,
            g: 255,
            b: 0,
            a: 128
        }
    );
    assert_eq!((b.blur_x.get(), b.blur_y.get()), (3 << 16, 4 << 16));
    assert_eq!(b.angle.get(), 102_943);
    assert_eq!(b.distance.get(), 2 << 16 | 32_768);
    assert_eq!(b.strength.get(), 294);
    assert_eq!(
        b.flags,
        swf::BevelFilterFlags::from_passes(2)
            | swf::BevelFilterFlags::COMPOSITE_SOURCE
            | swf::BevelFilterFlags::ON_TOP
            | swf::BevelFilterFlags::KNOCKOUT
    );

    // type=outer: neither inner nor onTop.
    let symbols = text_with_filters(vec![bevel_entry(flex_xfl::BevelData {
        bevel_type: Some("outer".to_string()),
        ..flex_xfl::BevelData::default()
    })]);
    let filters = placed_filters(&symbols);
    let swf::Filter::BevelFilter(b) = &filters[0] else {
        panic!("expected bevel filter");
    };
    assert_eq!(
        b.flags,
        swf::BevelFilterFlags::from_passes(1) | swf::BevelFilterFlags::COMPOSITE_SOURCE
    );
}

#[test]
fn bevel_mixed_order_and_retained_gates() {
    // Bevel between glow and blur keeps list order.
    let symbols = text_with_filters(vec![
        entry(flex_xfl::FilterKind::Glow(flex_xfl::GlowData::default())),
        bevel_entry(flex_xfl::BevelData::default()),
        entry(flex_xfl::FilterKind::Blur(flex_xfl::BlurData::default())),
    ]);
    let filters = placed_filters(&symbols);
    assert!(matches!(filters[0], swf::Filter::GlowFilter(_)));
    assert!(matches!(filters[1], swf::Filter::BevelFilter(_)));
    assert!(matches!(filters[2], swf::Filter::BlurFilter(_)));

    // Malformed highlight color gates; unknown type gates;
    // GradientBevel still Unknown-gates the element.
    for bad in [
        bevel_entry(flex_xfl::BevelData {
            highlight_color: Some("banana".to_string()),
            ..flex_xfl::BevelData::default()
        }),
        bevel_entry(flex_xfl::BevelData {
            shadow_color: Some("#GGGGGG".to_string()),
            ..flex_xfl::BevelData::default()
        }),
        bevel_entry(flex_xfl::BevelData {
            bevel_type: Some("sideways".to_string()),
            ..flex_xfl::BevelData::default()
        }),
        entry(flex_xfl::FilterKind::Unknown(
            "GradientBevelFilter".to_string(),
        )),
    ] {
        let symbols = text_with_filters(vec![bad]);
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    }
}

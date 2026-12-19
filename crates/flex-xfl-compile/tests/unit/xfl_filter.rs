//! Filter placement tests (slice E): drop-shadow encoding,
//! PlaceObject3 selection and span-delta filter omission.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use super::xfl_text::{symbol_with_text, text_element};

fn drop_shadow(blur: f64, strength: f64, knockout: bool) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::DropShadow(flex_xfl::DropShadowData {
            blur_x: Some(blur),
            blur_y: Some(blur),
            strength: Some(strength),
            quality: Some(3.0),
            knockout,
            ..flex_xfl::DropShadowData::default()
        }),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

pub(super) fn sprite_place_tags<'x, 'a>(
    lowerer: &'x flex_xfl_compile::Lowerer<'a>,
) -> Vec<&'x swf::PlaceObject<'a>> {
    lowerer
        .defs()
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineSprite(sprite) => Some(
                sprite
                    .tags
                    .iter()
                    .filter_map(|inner| match inner {
                        swf::Tag::PlaceObject(place) => Some(place.as_ref()),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .max_by_key(Vec::len)
        .expect("sprite tag")
}

#[test]
fn drop_shadow_filter_encodes_paired_fields() {
    // Mirrors the measured BreathCounter txtBreath placement:
    // PlaceObject3, black opaque, blur 3/3, angle 45deg default,
    // distance 0, strength 1.15, passes=quality=3 + composite.
    let mut element = text_element(true, "", "_sans", 45.8, 15.9);
    element.filters = vec![drop_shadow(3.0, 1.15, false)];
    let symbol = symbol_with_text("Stats", element);
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let places = sprite_place_tags(&lowerer);
    assert_eq!(places.len(), 1);
    let place = &places[0];
    assert_eq!(place.version, 3);
    let filters = place.filters.as_ref().expect("filters");
    assert_eq!(filters.len(), 1);
    let swf::Filter::DropShadowFilter(filter) = &filters[0] else {
        panic!("expected drop shadow filter");
    };
    assert_eq!(
        filter.color,
        swf::Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        }
    );
    assert_eq!(filter.blur_x.get(), 3 << 16);
    assert_eq!(filter.blur_y.get(), 3 << 16);
    assert_eq!(filter.angle.get(), 51471);
    assert_eq!(filter.distance.get(), 0);
    assert_eq!(filter.strength.get(), 294);
    assert_eq!(
        filter.flags,
        swf::DropShadowFilterFlags::from_passes(3) | swf::DropShadowFilterFlags::COMPOSITE_SOURCE
    );
}

#[test]
fn no_filters_places_placeobject2() {
    let symbol = symbol_with_text("Stats", text_element(true, "", "_sans", 45.8, 15.9));
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let places = sprite_place_tags(&lowerer);
    assert_eq!(places[0].version, 2);
    assert!(places[0].filters.is_none());
}

#[test]
fn span_modify_with_unchanged_filters_omits_them() {
    let mut first = instance_element("Inner", flex_xfl::Matrix2d::default());
    first.filters = vec![drop_shadow(3.0, 1.15, false)];
    let mut second = instance_element(
        "Inner",
        flex_xfl::Matrix2d {
            tx: 5.0,
            ..flex_xfl::Matrix2d::default()
        },
    );
    second.filters = vec![drop_shadow(3.0, 1.15, false)];
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let symbol = symbol_with(
        "Span",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![
                frame_with(vec![first], 0, None),
                frame_with(vec![second], 1, None),
            ],
        )]),
    );
    let symbols = vec![inner, symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_some());
    let places = sprite_place_tags(&lowerer);
    assert_eq!(places.len(), 2);
    assert_eq!(places[0].version, 3);
    assert!(places[0].filters.is_some());
    assert_eq!(places[1].action, swf::PlaceObjectAction::Modify);
    assert_eq!(places[1].version, 2);
    assert!(places[1].filters.is_none());
}

#[test]
fn overlay_and_add_instances_emit_po3_blend_bytes() {
    // Paired pins (spec-corroborated): BreastExpPlus Tan
    // overlay -> PO3 byte 13; EyeMakeup glare add -> byte 8.
    // First placements are version 3 carrying the blend.
    for (mode, want, byte) in [
        ("overlay", swf::BlendMode::Overlay, 13u8),
        ("add", swf::BlendMode::Add, 8u8),
    ] {
        let mut inst = instance_element("Inner", flex_xfl::Matrix2d::default());
        inst.raw_attrs
            .insert("blendMode".to_string(), mode.to_string());
        let inner = symbol_with(
            "Inner",
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
            )]),
        );
        let outer = symbol_with(
            "Outer",
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![inst], 0, None)],
            )]),
        );
        let symbols = vec![inner, outer];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[1]).is_some(), "{mode}");
        let places = sprite_place_tags(&lowerer);
        assert_eq!(places.len(), 1, "{mode}");
        assert_eq!(places[0].version, 3, "{mode}");
        assert_eq!(places[0].blend_mode, Some(want), "{mode}");
        assert_eq!(places[0].blend_mode.map(|b| b as u8), Some(byte), "{mode}");
    }
}

#[test]
fn span_modify_omits_unchanged_blend() {
    // EyeMakeup glare sprites carry dozens of frames; the paired
    // SWF has exactly one blend placement per sprite, so a span
    // Modify with unchanged blend emits no blend (PO2).
    let mut first = instance_element("Inner", flex_xfl::Matrix2d::default());
    first
        .raw_attrs
        .insert("blendMode".to_string(), "add".to_string());
    let mut second = instance_element(
        "Inner",
        flex_xfl::Matrix2d {
            tx: 5.0,
            ..flex_xfl::Matrix2d::default()
        },
    );
    second
        .raw_attrs
        .insert("blendMode".to_string(), "add".to_string());
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let symbol = symbol_with(
        "Span",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![
                frame_with(vec![first], 0, None),
                frame_with(vec![second], 1, None),
            ],
        )]),
    );
    let symbols = vec![inner, symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_some());
    let places = sprite_place_tags(&lowerer);
    assert_eq!(places.len(), 2);
    assert_eq!(places[0].version, 3);
    assert_eq!(places[0].blend_mode, Some(swf::BlendMode::Add));
    assert_eq!(places[1].action, swf::PlaceObjectAction::Modify);
    assert_eq!(places[1].version, 2);
    assert!(places[1].blend_mode.is_none());
}

#[test]
fn blend_mode_table_emits_placeobject3_bytes() {
    // Every authored value with a SWF byte, per the FXG `BlendMode`
    // ordinal table (`BlendMode.java:26-45`). Includes values that
    // previously gated the whole timeline (erase/layer/multiply).
    for (mode, want, byte) in [
        ("normal", swf::BlendMode::Normal, 0u8),
        ("layer", swf::BlendMode::Layer, 2u8),
        ("multiply", swf::BlendMode::Multiply, 3u8),
        ("screen", swf::BlendMode::Screen, 4u8),
        ("lighten", swf::BlendMode::Lighten, 5u8),
        ("darken", swf::BlendMode::Darken, 6u8),
        ("difference", swf::BlendMode::Difference, 7u8),
        ("add", swf::BlendMode::Add, 8u8),
        ("subtract", swf::BlendMode::Subtract, 9u8),
        ("invert", swf::BlendMode::Invert, 10u8),
        ("alpha", swf::BlendMode::Alpha, 11u8),
        ("erase", swf::BlendMode::Erase, 12u8),
        ("overlay", swf::BlendMode::Overlay, 13u8),
        ("hardlight", swf::BlendMode::HardLight, 14u8),
    ] {
        let mut inst = instance_element("Inner", flex_xfl::Matrix2d::default());
        inst.raw_attrs
            .insert("blendMode".to_string(), mode.to_string());
        let inner = symbol_with(
            "Inner",
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
            )]),
        );
        let outer = symbol_with(
            "Outer",
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![inst], 0, None)],
            )]),
        );
        let symbols = vec![inner, outer];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[1]).is_some(), "{mode}");
        let places = sprite_place_tags(&lowerer);
        assert_eq!(places.len(), 1, "{mode}");
        assert_eq!(places[0].version, 3, "{mode}");
        assert_eq!(places[0].blend_mode, Some(want), "{mode}");
        assert_eq!(places[0].blend_mode.map(|b| b as u8), Some(byte), "{mode}");
    }
}

#[test]
fn span_from_add_to_normal_emits_clearing_blend() {
    // `normal` is a real placement value (not omitted): a span
    // leaving an `add` keyframe for a `normal` one emits a Modify
    // carrying blend Normal so the player clears the prior blend.
    let mut first = instance_element("Inner", flex_xfl::Matrix2d::default());
    first
        .raw_attrs
        .insert("blendMode".to_string(), "add".to_string());
    let mut second = instance_element(
        "Inner",
        flex_xfl::Matrix2d {
            tx: 5.0,
            ..flex_xfl::Matrix2d::default()
        },
    );
    second
        .raw_attrs
        .insert("blendMode".to_string(), "normal".to_string());
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let symbol = symbol_with(
        "Span",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![
                frame_with(vec![first], 0, None),
                frame_with(vec![second], 1, None),
            ],
        )]),
    );
    let symbols = vec![inner, symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_some());
    let places = sprite_place_tags(&lowerer);
    assert_eq!(places.len(), 2);
    assert_eq!(places[0].blend_mode, Some(swf::BlendMode::Add));
    assert_eq!(places[1].action, swf::PlaceObjectAction::Modify);
    assert_eq!(places[1].version, 3);
    assert_eq!(places[1].blend_mode, Some(swf::BlendMode::Normal));
}

#[test]
fn blend_values_without_swf_byte_gate() {
    // FXG 2.0 PixelBender modes and `auto` have no PlaceObject3
    // byte (`BlendMode.java:47-63`); unknown spellings gate too.
    for mode in [
        "colordodge",
        "colorburn",
        "exclusion",
        "softlight",
        "hue",
        "saturation",
        "color",
        "luminosity",
        "auto",
        "bogus-mode",
    ] {
        let mut inst = instance_element("Inner", flex_xfl::Matrix2d::default());
        inst.raw_attrs
            .insert("blendMode".to_string(), mode.to_string());
        let inner = symbol_with(
            "Inner",
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
            )]),
        );
        let outer = symbol_with(
            "Outer",
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![inst], 0, None)],
            )]),
        );
        let symbols = vec![inner, outer];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[1]).is_none(), "{mode}");
    }
}

#[test]
fn unknown_filter_kind_gates() {
    // Generic unknown kinds and the two unevidenced
    // families (follow-up 74 inventory: no authored
    // XFL vocabulary in the pinned XSD or FFDec XFL
    // export; DisplacementMapFilter additionally has
    // no swf Filter variant) all gate loudly.
    for name in ["GlowFilter", "ConvolutionFilter", "DisplacementMapFilter"] {
        let mut unknown = text_element(true, "", "_sans", 10.0, 10.0);
        unknown.filters = vec![flex_xfl::FilterEntry {
            kind: flex_xfl::FilterKind::Unknown(name.to_string()),
            raw_attrs: std::collections::BTreeMap::new(),
        }];
        let symbol = symbol_with_text("UnknownF", unknown);
        let symbols = vec![symbol];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none(), "{name} gates");
    }
}

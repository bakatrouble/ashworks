//! Button-record filter tests: authored DropShadow filters
//! on button state elements emit per-record filter lists
//! (HasFilterList encoding), roundtripped through the swf
//! writer/reader; unknown kinds and group filters gate.

use super::xfl::{frame_with, rect_interior, shape_element};
use super::xfl_button::{button_records, button_symbol, roundtripped_records};

fn drop_shadow_filter(blur: f64, strength: f64) -> flex_xfl::FilterEntry {
    flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::DropShadow(flex_xfl::DropShadowData {
            blur_x: Some(blur),
            blur_y: Some(blur),
            strength: Some(strength),
            quality: Some(3.0),
            ..flex_xfl::DropShadowData::default()
        }),
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn filtered_shape(filters: Vec<flex_xfl::FilterEntry>) -> flex_xfl::TimelineElement {
    let mut element = shape_element(rect_interior());
    element.filters = filters;
    element
}

#[test]
fn filtered_button_record_roundtrips() {
    // Authored DropShadow on a button state element emits a
    // per-record filter list (HasFilterList), roundtripped
    // through the swf writer/reader encoding.
    let button = button_symbol(
        "FilterBtn",
        vec![frame_with(
            vec![filtered_shape(vec![drop_shadow_filter(3.0, 1.15)])],
            0,
            None,
        )],
    );
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let records = button_records(&lowerer);
    assert_eq!(records[0].filters.len(), 1);
    let parsed = roundtripped_records(&lowerer);
    assert_eq!(parsed.len(), 2, "Up records reused for missing states");
    let swf::Filter::DropShadowFilter(filter) = &parsed[0].filters[0] else {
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
    assert_eq!(filter.strength.get(), 294);
    assert_eq!(parsed[0].blend_mode, swf::BlendMode::Normal);
}

#[test]
fn blended_and_filtered_button_record_coexist() {
    // Blend + filters on one element both emit per record;
    // encoding order is filter list then blend byte (writer
    // and reader agree), pinned by the roundtrip.
    let mut element = filtered_shape(vec![drop_shadow_filter(3.0, 1.15)]);
    element
        .raw_attrs
        .insert("blendMode".to_string(), "add".to_string());
    let button = button_symbol("BlendFilterBtn", vec![frame_with(vec![element], 0, None)]);
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let parsed = roundtripped_records(&lowerer);
    assert_eq!(parsed[0].blend_mode, swf::BlendMode::Add);
    assert_eq!(parsed[0].blend_mode as u8, 8u8);
    assert_eq!(parsed[0].filters.len(), 1);
    assert!(matches!(
        parsed[0].filters[0],
        swf::Filter::DropShadowFilter(_)
    ));
}

#[test]
fn button_unknown_filter_kind_and_group_filters_gate() {
    // Non-DropShadow filter kinds gate the button exactly as
    // placement routes gate them (shared helper); group-level
    // filters gate (group has no record of its own).
    let unknown = filtered_shape(vec![flex_xfl::FilterEntry {
        kind: flex_xfl::FilterKind::Unknown("GlowFilter".to_string()),
        raw_attrs: std::collections::BTreeMap::new(),
    }]);
    let button = button_symbol("UnknownFilterBtn", vec![frame_with(vec![unknown], 0, None)]);
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let mut grouped = filtered_shape(vec![drop_shadow_filter(3.0, 1.15)]);
    grouped.kind = flex_xfl::ElementKind::Group;
    grouped.shape = None;
    grouped.members = vec![shape_element(rect_interior())];
    let button = button_symbol("GroupFilterBtn", vec![frame_with(vec![grouped], 0, None)]);
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn button_hit_frame_and_conflicting_state_sounds_gate() {
    // A sound on the Hit frame (index 3) has no transition slot
    // (hit state is never entered); two layers sounding the
    // same state conflict for one slot. Both gate.
    let mut hit_frame = frame_with(vec![shape_element(rect_interior())], 3, None);
    hit_frame
        .raw_attrs
        .insert("soundName".to_string(), "beep.wav".to_string());
    let up = frame_with(vec![shape_element(rect_interior())], 0, None);
    let button = button_symbol("HitSoundBtn", vec![up, hit_frame]);
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_none(),
        "hit-frame sound"
    );

    let mk_sound_frame = || {
        let mut f = frame_with(vec![], 1, None);
        f.raw_attrs
            .insert("soundName".to_string(), "beep.wav".to_string());
        f
    };
    let layer_a = flex_xfl::Layer {
        name: Some("S1".to_string()),
        layer_type: flex_xfl::LayerType::Normal,
        parent_layer_index: None,
        frames: vec![mk_sound_frame()],
        children: vec![],
        raw_attrs: std::collections::BTreeMap::new(),
    };
    let mut conflict = button_symbol(
        "ConflictSoundBtn",
        vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
    );
    let layers = &mut conflict.timeline.as_mut().expect("timeline").layers;
    layers.push(layer_a.clone());
    layers.push(layer_a);
    let symbols = vec![conflict];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_none(),
        "conflicting sounds"
    );
}

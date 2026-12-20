//! Button lowering tests (`flex_xfl_compile::xfl_sprite` button path).

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, solid, symbol_with,
    timeline_with,
};
use flex_xfl::Matrix2d;

pub(super) fn button_symbol(name: &str, frames: Vec<flex_xfl::Frame>) -> flex_xfl::SymbolItem {
    let mut symbol = symbol_with(
        name,
        timeline_with(vec![layer_with("L", flex_xfl::LayerType::Normal, frames)]),
    );
    symbol.symbol_type = flex_xfl::SymbolType::Button;
    symbol
}

pub(super) fn button_records(lowerer: &flex_xfl_compile::Lowerer<'_>) -> Vec<swf::ButtonRecord> {
    lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineButton2(button) => Some(button.records.clone()),
            _ => None,
        })
        .expect("button tag")
}

#[test]
fn button_two_frame_states_combine() {
    let mut over = rect_interior();
    over.fills[0].fill = solid("#00FF00");
    let button = button_symbol(
        "Btn",
        vec![
            frame_with(vec![shape_element(rect_interior())], 0, None),
            frame_with(vec![shape_element(over)], 1, None),
        ],
    );
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let records = button_records(&lowerer);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].states, swf::ButtonState::UP);
    assert_eq!(
        records[1].states,
        swf::ButtonState::OVER | swf::ButtonState::DOWN | swf::ButtonState::HIT_TEST
    );
    assert_eq!((records[0].depth, records[1].depth), (1, 1));
    assert_ne!(records[0].id, records[1].id);
}

#[test]
fn button_four_frame_states_and_hit_flag() {
    let mk = |hex: &str| {
        let mut interior = rect_interior();
        interior.fills[0].fill = solid(hex);
        shape_element(interior)
    };
    let button = button_symbol(
        "Btn4",
        vec![
            frame_with(vec![mk("#FF0000")], 0, None),
            frame_with(vec![mk("#00FF00")], 1, None),
            frame_with(vec![mk("#0000FF")], 2, None),
            frame_with(vec![mk("#FFFFFF")], 3, None),
        ],
    );
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let records = button_records(&lowerer);
    assert_eq!(records.len(), 4);
    assert_eq!(records[0].states, swf::ButtonState::UP);
    assert_eq!(records[1].states, swf::ButtonState::OVER);
    assert_eq!(records[2].states, swf::ButtonState::DOWN);
    assert_eq!(records[3].states, swf::ButtonState::HIT_TEST);
}

#[test]
fn button_shapes_dedup_unbaked_separately_from_sprites() {
    let up = vec![frame_with(vec![shape_element(rect_interior())], 0, None)];
    let a = button_symbol("BA", up.clone());
    let b = button_symbol("BB", up);
    let sprite = symbol_with(
        "S",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let symbols = vec![a, b, sprite];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    assert!(lowerer.symbol_sprite(&symbols[1]).is_some());
    assert!(lowerer.symbol_sprite(&symbols[2]).is_some());
    let shape_defs = lowerer
        .defs()
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineShape(_)))
        .count();
    // One unbaked char shared by both buttons + one baked for the sprite.
    assert_eq!(shape_defs, 2);
}

#[test]
fn button_instance_places_button_char() {
    let button = button_symbol(
        "Btn",
        vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
    );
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
            vec![frame_with(
                vec![instance_element("Btn", Matrix2d::default())],
                0,
                None,
            )],
        )])],
    };
    let symbols = vec![button];
    let tags = flex_xfl_compile::lower_document(&doc, &symbols).expect("lowered");
    let place = tags.iter().find_map(|t| match t {
        swf::Tag::PlaceObject(place) => Some(place),
        _ => None,
    });
    let is_button = lowerer_button_id(&tags);
    assert_eq!(
        place.unwrap().action,
        swf::PlaceObjectAction::Place(is_button)
    );
}

fn lowerer_button_id(tags: &[swf::Tag<'_>]) -> u16 {
    tags.iter()
        .find_map(|t| match t {
            swf::Tag::DefineButton2(button) => Some(button.id),
            _ => None,
        })
        .expect("button def")
}

#[test]
fn gated_symbol_shapes() {
    let tweened = symbol_with(
        "Tweened",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(
                vec![shape_element(rect_interior())],
                0,
                Some("motion"),
            )],
        )]),
    );
    let mut text_button = button_symbol(
        "TxtBtn",
        vec![frame_with(
            vec![flex_xfl::TimelineElement {
                kind: flex_xfl::ElementKind::Text,
                ..shape_element(rect_interior())
            }],
            0,
            None,
        )],
    );
    text_button.symbol_type = flex_xfl::SymbolType::Button;
    let symbols = vec![tweened, text_button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}

pub(super) fn roundtripped_records(
    lowerer: &flex_xfl_compile::Lowerer<'_>,
) -> Vec<swf::ButtonRecord> {
    // Serialize the emitted DefineButton2 (rebuilt from its
    // cloned records; swf::Tag is not Clone) and parse it back.
    let (id, records) = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineButton2(button) => Some((button.id, button.records.clone())),
            _ => None,
        })
        .expect("button tag");
    let tag = swf::Tag::DefineButton2(Box::new(swf::Button {
        id,
        is_track_as_menu: false,
        records,
        actions: Vec::new(),
    }));
    let mut buf = Vec::new();
    swf::write::write_tag(&tag, 10, &mut buf).expect("write tag");
    let back = swf::read::Reader::new(&buf, 10)
        .read_tag()
        .expect("read tag");
    let swf::Tag::DefineButton2(parsed) = back else {
        panic!("expected DefineButton2, got {back:?}");
    };
    parsed.records
}

fn blended_shape(mode: &str) -> flex_xfl::TimelineElement {
    let mut element = shape_element(rect_interior());
    element
        .raw_attrs
        .insert("blendMode".to_string(), mode.to_string());
    element
}

#[test]
fn blended_button_records_carry_per_record_blend() {
    // Per-state authored blendMode emits per-record: Up=add,
    // Over=multiply (reused for DOWN|HIT by the fill rule).
    // Asserted on the Tag records and through a swf
    // write/read roundtrip of the DefineButton2 encoding.
    let button = button_symbol(
        "BlendBtn",
        vec![
            frame_with(vec![blended_shape("add")], 0, None),
            frame_with(vec![blended_shape("multiply")], 1, None),
        ],
    );
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    let records = button_records(&lowerer);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].states, swf::ButtonState::UP);
    assert_eq!(records[0].blend_mode, swf::BlendMode::Add);
    assert_eq!(
        records[1].states,
        swf::ButtonState::OVER | swf::ButtonState::DOWN | swf::ButtonState::HIT_TEST
    );
    assert_eq!(records[1].blend_mode, swf::BlendMode::Multiply);
    // Encoding roundtrip: writer sets HasBlendMode + byte when
    // blend != Normal; reader returns the same modes.
    let parsed = roundtripped_records(&lowerer);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].blend_mode, swf::BlendMode::Add);
    assert_eq!(parsed[0].blend_mode as u8, 8u8);
    assert_eq!(parsed[1].blend_mode, swf::BlendMode::Multiply);
    assert_eq!(parsed[1].blend_mode as u8, 3u8);
}

#[test]
fn unblended_and_normal_button_records_stay_normal() {
    // Absent blendMode and authored "normal" both emit
    // ButtonRecord.blend_mode == Normal (no blend byte).
    let plain = button_symbol(
        "PlainBtn",
        vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
    );
    let normal = button_symbol(
        "NormalBtn",
        vec![frame_with(vec![blended_shape("normal")], 0, None)],
    );
    let symbols = vec![plain, normal];
    for symbol in &symbols {
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(symbol).is_some());
        let records = button_records(&lowerer);
        assert!(
            records
                .iter()
                .all(|r| r.blend_mode == swf::BlendMode::Normal),
            "unblended/normal records carry no blend"
        );
        assert!(
            records.iter().all(|r| r.filters.is_empty()),
            "unfiltered records carry no filter list"
        );
    }
}

#[test]
fn button_blend_gated_values_and_group_blend_gate() {
    // Values without a SWF byte (shared table) gate the button;
    // a group-level blend gates (group has no record of its own).
    for mode in ["colordodge", "auto", "bogus-mode"] {
        let button = button_symbol(
            "GateBtn",
            vec![frame_with(vec![blended_shape(mode)], 0, None)],
        );
        let symbols = vec![button];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(lowerer.symbol_sprite(&symbols[0]).is_none(), "{mode}");
    }
    let mut grouped = shape_element(rect_interior());
    grouped.kind = flex_xfl::ElementKind::Group;
    grouped.shape = None;
    grouped.members = vec![shape_element(rect_interior())];
    grouped
        .raw_attrs
        .insert("blendMode".to_string(), "add".to_string());
    let button = button_symbol("GroupBlendBtn", vec![frame_with(vec![grouped], 0, None)]);
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn button_cache_as_bitmap_true_gates_false_lowers() {
    // ButtonRecord has no cache field (swf crate types), so
    // authored cacheAsBitmap="true" gates the button;
    // "false" is the default and lowers unchanged.
    for (value, lowers) in [("true", false), ("false", true)] {
        let mut element = shape_element(rect_interior());
        element
            .raw_attrs
            .insert("cacheAsBitmap".to_string(), value.to_string());
        let button = button_symbol("CacheBtn", vec![frame_with(vec![element], 0, None)]);
        let symbols = vec![button];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert_eq!(
            lowerer.symbol_sprite(&symbols[0]).is_some(),
            lowers,
            "cacheAsBitmap={value}"
        );
    }
}

#[test]
fn button_primitive_element_lowers_like_shape() {
    // Primitives arrive with a synthesized shape interior
    // (flex-xfl primitive synthesis) and place through the
    // identical button-record route as shapes.
    let mut prim = shape_element(rect_interior());
    prim.kind = flex_xfl::ElementKind::Primitive;
    let button = button_symbol("PrimBtn", vec![frame_with(vec![prim], 0, None)]);
    let symbols = vec![button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(
        lowerer.symbol_sprite(&symbols[0]).is_some(),
        "button primitive lowers"
    );
    let records = button_records(&lowerer);
    assert!(
        records.iter().any(|r| r.states == swf::ButtonState::UP),
        "primitive records an UP state: {records:?}"
    );
}

#[test]
fn button_symbol_instance_loop_mode_gates() {
    // Graphic loopMode/firstFrame on a symbol instance inside
    // a button state gates, mirroring the sprite route.
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let mut inst = instance_element("Inner", Matrix2d::default());
    inst.raw_attrs
        .insert("loopMode".to_string(), "play once".to_string());
    let button = button_symbol("LoopBtn", vec![frame_with(vec![inst], 0, None)]);
    let symbols = vec![inner, button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_none());
}

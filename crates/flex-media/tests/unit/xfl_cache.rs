//! cacheAsBitmap placement tests (PO3 cache flag) and the
//! graphic loopMode/firstFrame gate tests: authored
//! cacheAsBitmap="true" sets the cache flag on symbol/
//! shape placements; loop attrs gate (no placement field).

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use super::xfl_filter::sprite_place_tags;
use super::xfl_merge::{defined_shapes, plain_rect};

fn outer_with_instance(inst: flex_xfl::TimelineElement) -> Vec<flex_xfl::SymbolItem> {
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
    vec![inner, outer]
}

#[test]
fn cached_symbol_instance_places_po3_cache_flag() {
    // cacheAsBitmap="true" -> PO3 HasCacheAsBitmap byte,
    // roundtripped through the swf writer/reader.
    let mut inst = instance_element("Inner", flex_xfl::Matrix2d::default());
    inst.raw_attrs
        .insert("cacheAsBitmap".to_string(), "true".to_string());
    let symbols = outer_with_instance(inst);
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_some());
    let places = sprite_place_tags(&lowerer);
    assert_eq!(places.len(), 1);
    assert_eq!(places[0].version, 3);
    assert_eq!(places[0].is_bitmap_cached, Some(true));
    // PlaceObject is not Clone; rebuild an owned copy of the
    // scalar fields for the encoding roundtrip.
    assert!(
        places[0].name.is_some(),
        "instance_element names its element"
    );
    let owned = swf::PlaceObject {
        version: places[0].version,
        action: places[0].action,
        depth: places[0].depth,
        matrix: places[0].matrix,
        color_transform: places[0].color_transform,
        ratio: None,
        name: Some(swf::SwfStr::from_utf8_str("inst")),
        clip_depth: None,
        class_name: None,
        filters: None,
        background_color: None,
        blend_mode: None,
        clip_actions: None,
        has_image: false,
        is_bitmap_cached: places[0].is_bitmap_cached,
        is_visible: None,
        amf_data: None,
    };
    let tag = swf::Tag::PlaceObject(Box::new(owned));
    let mut buf = Vec::new();
    swf::write::write_tag(&tag, 10, &mut buf).expect("write tag");
    let back = swf::read::Reader::new(&buf, 10)
        .read_tag()
        .expect("read tag");
    let swf::Tag::PlaceObject(parsed) = back else {
        panic!("expected PlaceObject, got {back:?}");
    };
    assert_eq!(parsed.version, 3);
    assert_eq!(parsed.is_bitmap_cached, Some(true));
}

#[test]
fn cache_as_bitmap_false_places_po2_without_flag() {
    let mut inst = instance_element("Inner", flex_xfl::Matrix2d::default());
    inst.raw_attrs
        .insert("cacheAsBitmap".to_string(), "false".to_string());
    let symbols = outer_with_instance(inst);
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_some());
    let places = sprite_place_tags(&lowerer);
    assert_eq!(places[0].version, 2);
    assert_eq!(places[0].is_bitmap_cached, None);
}

#[test]
fn cache_as_bitmap_unknown_value_and_graphic_loop_attrs_gate() {
    // Unknown cacheAsBitmap spelling gates (never silently
    // ignored). Authored graphic loop modes gate: PlaceObject
    // has no playback-offset field and the shared per-symbol
    // sprite cannot encode per-instance loop/play-once/
    // single-frame (recorded gap). Note the authored attr is
    // `loop`/`loopType` (JPEXS schema + Phoenix parser), not
    // the `loopMode` spelling the original gate checked.
    for (key, value) in [
        ("cacheAsBitmap", "bogus"),
        ("loopMode", "play once"),
        ("loopMode", "single frame"),
        ("loop", "play once"),
        ("loop", "single frame"),
        ("loop", "ping pong"),
        ("loop", "banana"),
        ("loopType", "play once"),
        ("firstFrame", "5"),
        ("firstFrame", "banana"),
        ("firstFrame", "-1"),
    ] {
        let mut inst = instance_element("Inner", flex_xfl::Matrix2d::default());
        inst.raw_attrs.insert(key.to_string(), value.to_string());
        let symbols = outer_with_instance(inst);
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[1]).is_none(),
            "{key}={value}"
        );
    }
}

#[test]
fn graphic_loop_default_values_lower() {
    // Explicit default spellings carry no playback offset:
    // loop="loop" (schema default, written routinely) and
    // firstFrame="0" lower as plain placements.
    for (key, value) in [("loop", "loop"), ("loopMode", "loop"), ("firstFrame", "0")] {
        let mut inst = instance_element("Inner", flex_xfl::Matrix2d::default());
        inst.raw_attrs.insert(key.to_string(), value.to_string());
        let symbols = outer_with_instance(inst);
        let mut lowerer = flex_media::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[1]).is_some(),
            "{key}={value} must lower"
        );
    }
}

#[test]
fn cached_shape_places_po3_and_blocks_merge() {
    // cacheAsBitmap="true" on a shape element places PO3 with
    // the cache flag and blocks the per-frame merge (like
    // filtered/blended shapes): the cached shape keeps its own
    // placement.
    let mut cached = shape_element(plain_rect("#000000"));
    cached
        .raw_attrs
        .insert("cacheAsBitmap".to_string(), "true".to_string());
    let symbol = symbol_with(
        "Cached",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(
                vec![cached, shape_element(plain_rect("#00FF00"))],
                0,
                None,
            )],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == id => Some(s),
            _ => None,
        })
        .expect("sprite");
    let places: Vec<(u16, u8, Option<bool>)> = sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::PlaceObject(p) => Some((p.depth, p.version, p.is_bitmap_cached)),
            _ => None,
        })
        .collect();
    assert_eq!(places, [(1, 3, Some(true)), (2, 2, None)]);
    assert_eq!(defined_shapes(&lowerer).len(), 2);
}

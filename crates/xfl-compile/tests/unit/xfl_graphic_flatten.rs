//! Single-shape graphic flattening pins (see
//! `single_shape_in_snapshot` in xfl_graphic): single-shape
//! graphic placements place the shape character directly (a
//! Graphic), never a wrapper sprite, on both the plain and
//! loop-baked paths.

use super::xfl::{frame_with, instance_element, layer_with, symbol_with, timeline_with};
use super::xfl_graphic::{graphic_symbol, placed_characters_per_frame};
use ash_xfl::Matrix2d;

/// True when `id` is a DefineShape character in `defs`
/// (a direct Graphic placement, not a wrapper sprite).
fn is_shape_char(defs: &[swf::Tag<'_>], id: u16) -> bool {
    defs.iter()
        .any(|t| matches!(t, swf::Tag::DefineShape(s) if s.id == id))
}

#[test]
fn graphic_single_shape_plain_placement_places_shape_char() {
    // A parent swapping single-shape graphic symbols at one
    // depth (the Him hand shape: holding/release graphics)
    // places the shape characters directly, as Flash
    // authoring emits. Wrapper MovieClip sprites would keep
    // the wrong character on timeline rewinds in players
    // whose rewind survival checks character id only for
    // Graphic children.
    let graphic_a = graphic_symbol("GSymA", &["#FF0000"]);
    let graphic_b = graphic_symbol("GSymB", &["#00FF00"]);
    let frame_a = |index, reference: &str| {
        let mut instance = instance_element(reference, Matrix2d::default());
        instance
            .raw_attrs
            .insert("loop".to_string(), "loop".to_string());
        frame_with(vec![instance], index, None)
    };
    let parent = symbol_with(
        "Parent",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_a(0, "GSymA"), frame_a(1, "GSymB")],
        )]),
    );
    let symbols = vec![graphic_a, graphic_b, parent];
    let leaked: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(leaked);
    let parent_id = lowerer.symbol_sprite(&leaked[2]).expect("parent lowers");
    let sequence = placed_characters_per_frame(&lowerer, parent_id);
    assert_eq!(sequence.len(), 2, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert!(
        sequence.iter().all(|id| is_shape_char(lowerer.defs(), *id)),
        "shape characters placed directly, not wrapper sprites: {sequence:?}"
    );
}

#[test]
fn document_prunes_dead_single_shape_graphic_wrapper() {
    let graphic = graphic_symbol("GSym", &["#FF0000"]);
    let doc = ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![instance_element("GSym", Matrix2d::default())],
                0,
                None,
            )],
        )])],
    };
    let symbols = vec![graphic];
    let tags = ash_xfl_compile::lower_document(&doc, &symbols).expect("lowered");
    assert!(
        tags.iter().any(|t| matches!(t, swf::Tag::DefineShape(_))),
        "shape character placed directly"
    );
    assert!(
        tags.iter().all(|t| !matches!(t, swf::Tag::DefineSprite(_))),
        "dead single-shape graphic wrapper sprite pruned"
    );
}

#[test]
fn graphic_single_shape_baked_variant_places_shape_char() {
    // Loop-baked variants of single-shape graphic frames also
    // flatten to the shape character (no variant sprite).
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = {
        let mut instance = instance_element("GSym", Matrix2d::default());
        instance
            .raw_attrs
            .insert("loop".to_string(), "play once".to_string());
        let mut frame = frame_with(vec![instance], 0, None);
        frame.duration = 2;
        symbol_with(
            "Parent",
            timeline_with(vec![layer_with(
                "L",
                ash_xfl::LayerType::Normal,
                vec![frame],
            )]),
        )
    };
    let symbols = vec![graphic, parent];
    let leaked: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(leaked);
    let parent_id = lowerer.symbol_sprite(&leaked[1]).expect("parent lowers");
    let sequence = placed_characters_per_frame(&lowerer, parent_id);
    assert_eq!(sequence.len(), 2, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert!(
        sequence.iter().all(|id| is_shape_char(lowerer.defs(), *id)),
        "baked variants are shape characters: {sequence:?}"
    );
}

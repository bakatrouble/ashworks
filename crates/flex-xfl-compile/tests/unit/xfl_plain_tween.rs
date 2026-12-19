//! Plain-spec shape/classic instance pairs (FLEX-64
//! follow-up 67): top-level and group-member instance
//! pairs whose graphic-loop specs are Plain (loop +
//! firstFrame=0, incl. absent loop attrs) interpolate
//! via the landed clone path with no variant
//! substitution; bakeable specs keep the f53/f59/f62
//! variant carriage. Gated specs (reverse/malformed/
//! lastFrame) still gate at validation. Hinted-span
//! instance pairs stay gated upstream (shape-leaf
//! pairing admits shape leaves only).

use super::xfl::{frame_with, instance_element, layer_with, symbol_with, timeline_with};
use super::xfl_graphic::{graphic_symbol, placed_characters_per_frame};
use super::xfl_tween::{looped_grouped, mover_symbol, mover_tx};
use flex_xfl::Matrix2d;

#[test]
fn graphic_plain_shape_span_group_member_pairs_lower() {
    // Start member bakes (loop+1), end member Plain:
    // interior clones carry the start spec (variants
    // cycle), the end keyframe places the authored
    // Plain element (original character).
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = mover_symbol(
        looped_grouped(0.0, "loop", "1", 1),
        looped_grouped(90.0, "loop", "0", 1),
        3,
        "shape",
        None,
    );
    let symbols = vec![graphic, parent];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("plain-end group pair lowers");
    let sequence = placed_characters_per_frame(&lowerer, sprite_id);
    assert_eq!(sequence.len(), 4, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[0], "interior clones carry start spec");
    assert_ne!(sequence[3], sequence[0], "end frame is the Plain element");
    assert_ne!(sequence[3], sequence[1]);
    assert_eq!(mover_tx(&lowerer, sprite_id), vec![0, 600, 1200, 1800]);
}

#[test]
fn graphic_plain_shape_span_top_level_pair_lowers() {
    // Both ends Plain (loop+0): clone-interpolated
    // matrix, original character at every frame.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = mover_symbol(
        looped_grouped(0.0, "loop", "0", 0),
        looped_grouped(90.0, "loop", "0", 0),
        3,
        "shape",
        None,
    );
    let symbols = vec![graphic, parent];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("plain shape pair lowers");
    let sequence = placed_characters_per_frame(&lowerer, sprite_id);
    assert_eq!(sequence.len(), 4, "{sequence:?}");
    assert!(sequence.windows(2).all(|w| w[0] == w[1]), "{sequence:?}");
    assert_eq!(mover_tx(&lowerer, sprite_id), vec![0, 600, 1200, 1800]);
}

#[test]
fn graphic_plain_classic_span_pair_lowers() {
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = mover_symbol(
        looped_grouped(0.0, "loop", "0", 0),
        looped_grouped(90.0, "loop", "0", 0),
        3,
        "classic",
        None,
    );
    let symbols = vec![graphic, parent];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    let sprite_id = lowerer
        .symbol_sprite(&symbols[1])
        .expect("plain classic pair lowers");
    let sequence = placed_characters_per_frame(&lowerer, sprite_id);
    assert!(sequence.windows(2).all(|w| w[0] == w[1]), "{sequence:?}");
    assert_eq!(mover_tx(&lowerer, sprite_id), vec![0, 600, 1200, 1800]);
}

#[test]
fn graphic_gated_spec_shape_span_pair_still_gates() {
    // Reverse mode has no pinned semantics: gated spec
    // at either end gates the pair (loud, pre-emission).
    for (mode_a, mode_b) in [("reverse", "loop"), ("loop", "reverse")] {
        let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
        let parent = mover_symbol(
            looped_grouped(0.0, mode_a, "0", 0),
            looped_grouped(90.0, mode_b, "0", 0),
            3,
            "shape",
            None,
        );
        let symbols = vec![graphic, parent];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert!(
            lowerer.symbol_sprite(&symbols[1]).is_none(),
            "{mode_a}->{mode_b} gates"
        );
    }
}

#[test]
fn graphic_loop_inside_shape_tween_differing_plain_end_lowers() {
    // Start Loop{1} vs end Plain (loop+0): per-frame
    // carriage (f59) — interior clones carry the START
    // spec (variants cycle), the end keyframe places
    // the authored Plain element (original character).
    // Supersedes the f53 gate pin for plain end specs;
    // gated end specs still gate (xfl_plain_tween).
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let mut start_inst = instance_element("GSym", Matrix2d::default());
    start_inst
        .raw_attrs
        .insert("loop".to_string(), "loop".to_string());
    start_inst
        .raw_attrs
        .insert("firstFrame".to_string(), "1".to_string());
    let mut end_inst = instance_element("GSym", Matrix2d::default());
    end_inst
        .raw_attrs
        .insert("loop".to_string(), "loop".to_string());
    end_inst
        .raw_attrs
        .insert("firstFrame".to_string(), "0".to_string());
    let mut start_frame = frame_with(vec![start_inst], 0, Some("shape"));
    start_frame.duration = 3;
    let end_frame = frame_with(vec![end_inst], 3, None);
    let parent = symbol_with(
        "Parent",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![start_frame, end_frame],
        )]),
    );
    let symbols = vec![graphic, parent];
    let leaked: &'static [flex_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = flex_xfl_compile::Lowerer::new(leaked);
    let parent_id = lowerer
        .symbol_sprite(&leaked[1])
        .expect("differing plain-end pair lowers");
    let sequence = placed_characters_per_frame(&lowerer, parent_id);
    assert_eq!(sequence.len(), 4, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[0], "interior clones carry start spec");
    assert_ne!(sequence[3], sequence[0], "end frame is the Plain element");
    assert_ne!(sequence[3], sequence[1]);
}

#![allow(
    clippy::cast_possible_truncation,
    reason = "test fixtures use small authored values"
)]
//! Graphic-loop corrective/tween-span pins: motion/
//! classic, motion-object and shape self-pair spans
//! bake; differing/hinted shape pairs gate. Sound-
//! bearing symbols: see xfl_graphic and stream-package pins.

use super::xfl::{frame_with, instance_element, layer_with, symbol_with, timeline_with};
use super::xfl_graphic::{graphic_symbol, placed_characters_per_frame};
use flex_xfl::Matrix2d;

#[test]
fn graphic_loop_inside_motion_tween_bakes() {
    // Classic motion span: matrix interpolates per frame
    // while the character cycles graphic frames 1,0,1,0
    // (firstFrame=1, 2-frame symbol, span start = elapsed 0).
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let start_inst = {
        let mut inst = instance_element(
            "GSym",
            Matrix2d {
                tx: 0.0,
                ..Matrix2d::default()
            },
        );
        inst.raw_attrs
            .insert("loop".to_string(), "loop".to_string());
        inst.raw_attrs
            .insert("firstFrame".to_string(), "1".to_string());
        inst
    };
    let end_inst = {
        let mut inst = instance_element(
            "GSym",
            Matrix2d {
                tx: 100.0,
                ..Matrix2d::default()
            },
        );
        inst.raw_attrs
            .insert("loop".to_string(), "loop".to_string());
        inst.raw_attrs
            .insert("firstFrame".to_string(), "1".to_string());
        inst
    };
    let mut start_frame = frame_with(vec![start_inst], 0, Some("motion"));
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
    let mut lowerer = flex_media::Lowerer::new(leaked);
    let parent_id = lowerer
        .symbol_sprite(&leaked[1])
        .expect("motion tween bakes");
    let sequence = placed_characters_per_frame(&lowerer, parent_id);
    assert_eq!(sequence.len(), 4);
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[0]);
    assert_eq!(sequence[3], sequence[1]);
}

#[test]
fn graphic_loop_inside_shape_tween_bakes() {
    // Identical self-pair in a shape span: the looped
    // instance pairs with itself at both ends (same
    // loop/firstFrame attrs); interior frames place the
    // matrix-interpolated clone (tx 0,30,60 px) while the
    // graphic character cycles 1,0,1,0; the end keyframe
    // places the authored element (tx 90 px) with elapsed
    // counted from the span frame (predecessor rule).
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let looped = |tx: f64| {
        let mut inst = instance_element(
            "GSym",
            Matrix2d {
                tx,
                ..Matrix2d::default()
            },
        );
        inst.raw_attrs
            .insert("loop".to_string(), "loop".to_string());
        inst.raw_attrs
            .insert("firstFrame".to_string(), "1".to_string());
        inst
    };
    let mut start_frame = frame_with(vec![looped(0.0)], 0, Some("shape"));
    start_frame.duration = 3;
    let end_frame = frame_with(vec![looped(90.0)], 3, None);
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
    let mut lowerer = flex_media::Lowerer::new(leaked);
    let parent_id = lowerer
        .symbol_sprite(&leaked[1])
        .expect("shape span self-pair bakes");
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == parent_id => Some(s),
            _ => None,
        })
        .expect("parent sprite");
    let mut current = (0u16, 0i32);
    let mut frames: Vec<(u16, i32)> = Vec::new();
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(place) if place.depth == 1 => {
                let id = super::xfl_graphic::PlaceActionId::id(&place.action).unwrap_or(current.0);
                let tx = place.matrix.map_or(current.1, |m| m.tx.get());
                current = (id, tx);
            }
            swf::Tag::ShowFrame => frames.push(current),
            _ => {}
        }
    }
    assert_eq!(frames.len(), 4, "{frames:?}");
    assert_eq!(
        frames.iter().map(|f| f.1).collect::<Vec<_>>(),
        vec![0, 600, 1200, 1800],
        "matrix-interpolated clone tx per frame"
    );
    assert_ne!(frames[0].0, frames[1].0);
    assert_eq!(frames[2].0, frames[0].0);
    assert_eq!(frames[3].0, frames[1].0, "end keyframe counts span elapsed");
}

#[test]
fn graphic_loop_inside_shape_tween_differing_pair_gates() {
    // A shape-span pair that does not pair the looped
    // instance with itself (different firstFrame at the
    // end keyframe) stays gated upstream: interior clones
    // carry the START loop spec, so a divergent end spec
    // has no evidenced per-frame meaning.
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
    let mut lowerer = flex_media::Lowerer::new(leaked);
    assert!(lowerer.symbol_sprite(&leaked[1]).is_none());
}

#[test]
fn graphic_loop_inside_hinted_shape_span_gates() {
    // Hinted morph spans route through shape-leaf pairing
    // upstream (hinted_leaves admits shape/primitive leaves
    // only), so a looped instance pair gates there even
    // though the specs match: no evidenced hinted form.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let looped = |tx: f64| {
        let mut inst = instance_element(
            "GSym",
            Matrix2d {
                tx,
                ..Matrix2d::default()
            },
        );
        inst.raw_attrs
            .insert("loop".to_string(), "loop".to_string());
        inst.raw_attrs
            .insert("firstFrame".to_string(), "1".to_string());
        inst
    };
    let mut start_frame = frame_with(vec![looped(0.0)], 0, Some("shape"));
    start_frame.duration = 3;
    start_frame.has_morph_hints = true;
    let end_frame = frame_with(vec![looped(90.0)], 3, None);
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
    let mut lowerer = flex_media::Lowerer::new(leaked);
    assert!(lowerer.symbol_sprite(&leaked[1]).is_none());
}

#[test]
fn graphic_loop_inside_motion_object_span_bakes() {
    use flex_xfl::{MotionKeyframe, MotionObject, MotionProperty, MotionSettings};
    let key = |time: f64, anchor: f64, prev: (f64, f64), next: (f64, f64)| MotionKeyframe {
        time,
        anchor,
        previous: prev,
        next,
    };
    let prop = MotionProperty {
        id: "Motion_X".to_string(),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes: vec![
            key(0.0, 0.0, (0.0, 0.0), (4000.0 / 3.0, 40.0 / 3.0)),
            key(
                4000.0,
                40.0,
                (-4000.0 / 3.0, 40.0 - 40.0 / 3.0),
                (0.0, 40.0),
            ),
        ],
        raw_attrs: std::collections::BTreeMap::new(),
    };
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let mut start_inst = instance_element("GSym", Matrix2d::default());
    start_inst
        .raw_attrs
        .insert("loop".to_string(), "loop".to_string());
    start_inst
        .raw_attrs
        .insert("firstFrame".to_string(), "1".to_string());
    let end_inst = {
        let mut inst = instance_element("GSym", Matrix2d::default());
        inst.raw_attrs
            .insert("loop".to_string(), "loop".to_string());
        inst.raw_attrs
            .insert("firstFrame".to_string(), "1".to_string());
        inst
    };
    let mut start_frame = frame_with(vec![start_inst], 0, Some("motion object"));
    start_frame.duration = 4;
    start_frame.motion_object = Some(MotionObject {
        time_scale: 24000.0,
        duration: 4000.0,
        time_maps: vec![],
        settings: MotionSettings::default(),
        properties: vec![prop],
    });
    let end_frame = frame_with(vec![end_inst], 4, None);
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
    let mut lowerer = flex_media::Lowerer::new(leaked);
    let parent_id = lowerer
        .symbol_sprite(&leaked[1])
        .expect("motion-object span bakes");
    // Per-frame (character, tx twips): graphic frames cycle
    // 1,0,1,0,1 (firstFrame=1) while Motion_X interpolates
    // 0,10,20,30,40 px linearly.
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == parent_id => Some(s),
            _ => None,
        })
        .expect("parent sprite");
    let mut current = (0u16, 0i32);
    let mut frames: Vec<(u16, i32)> = Vec::new();
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(place) if place.depth == 1 => {
                let id = super::xfl_graphic::PlaceActionId::id(&place.action).unwrap_or(current.0);
                let tx = place.matrix.map_or(current.1, |m| m.tx.get());
                current = (id, tx);
            }
            swf::Tag::ShowFrame => frames.push(current),
            _ => {}
        }
    }
    assert_eq!(frames.len(), 5, "{frames:?}");
    assert_eq!(
        frames.iter().map(|f| f.1).collect::<Vec<_>>(),
        // Interior frames follow the curve; the end keyframe
        // places the authored element (landed boundary rule).
        vec![0, 200, 400, 600, 0],
        "Motion_X curve per frame"
    );
    assert_ne!(frames[0].0, frames[1].0);
    assert_eq!(frames[2].0, frames[0].0);
    assert_eq!(frames[3].0, frames[1].0);
    assert_eq!(frames[4].0, frames[0].0, "end keyframe counts span elapsed");
}

#[test]
fn graphic_loop_over_stop_sound_symbol_bakes() {
    use super::xfl_graphic::{root_sequence, sound_char_id, sound_doc_lower, sprite_sounds};
    // Stop-sync on frame 1, play once: silent frame-0
    // variant; the Stop tag rides the frame-1 variant,
    // held (same character) on the third frame so it
    // cannot refire there.
    let tags = sound_doc_lower(
        &[(1, &[("soundSync", "stop")])],
        &[("loop", "play once")],
        false,
    )
    .expect("stop sound bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[1], "held frame-1 variant: no refire");
    assert!(sprite_sounds(&tags, sequence[0]).is_empty());
    assert_eq!(
        sprite_sounds(&tags, sequence[1]),
        vec![(sound_char_id(&tags), swf::SoundEvent::Stop, 1)]
    );
    // Stop on frame 0, loop from firstFrame=1: shown
    // frames are 1,0,1 — the frame-0 variant (with the
    // Stop tag) shows at the wrap re-entry only.
    let tags = sound_doc_lower(
        &[(0, &[("soundSync", "stop")])],
        &[("loop", "loop"), ("firstFrame", "1")],
        false,
    )
    .expect("stop wrap bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[0], "wrap re-shows frame 1");
    assert!(sprite_sounds(&tags, sequence[0]).is_empty());
    assert_eq!(
        sprite_sounds(&tags, sequence[1]),
        vec![(sound_char_id(&tags), swf::SoundEvent::Stop, 1)]
    );
}

#[test]
fn graphic_loop_over_start_then_stop_cross_frame_bakes() {
    // Start on frame 0, Stop on frame 1 (same sound):
    // the cross-frame sequence survives variant chopping.
    use super::xfl_graphic::{root_sequence, sound_char_id, sound_doc_lower, sprite_sounds};
    let tags = sound_doc_lower(
        &[
            (0, &[("soundSync", "start")][..]),
            (1, &[("soundSync", "stop")][..]),
        ],
        &[("loop", "play once")],
        false,
    )
    .expect("start-stop bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[1]);
    let sound_id = sound_char_id(&tags);
    assert_eq!(
        sprite_sounds(&tags, sequence[0]),
        vec![(sound_id, swf::SoundEvent::Start, 1)]
    );
    assert_eq!(
        sprite_sounds(&tags, sequence[1]),
        vec![(sound_id, swf::SoundEvent::Stop, 1)]
    );
}

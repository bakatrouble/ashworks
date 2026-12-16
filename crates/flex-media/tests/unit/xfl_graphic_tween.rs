#![allow(
    clippy::cast_possible_truncation,
    reason = "test fixtures use small authored values"
)]
//! Graphic-loop corrective/tween-span pins: sound-bearing
//! symbols decline baking; motion/classic, motion-object
//! and shape self-pair spans bake; differing/hinted shape
//! pairs gate.

use super::xfl::{frame_with, instance_element, layer_with, symbol_with, timeline_with};
use super::xfl_graphic::{graphic_symbol, placed_characters_per_frame};
use flex_xfl::Matrix2d;

#[test]
fn graphic_loop_over_sound_symbol_gates() {
    // Corrective: variant baking drops non-placement tags;
    // a symbol whose sprite stream carries sound tags must
    // decline baking (whole lowering gates) rather than
    // silently lose audio. Sound-free symbols still bake.
    use super::xfl_sound_pkg::wav_pcm16_mono;
    let mut graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let frame = &mut graphic.timeline.as_mut().unwrap().layers[0].frames[0];
    frame
        .raw_attrs
        .insert("soundName".to_string(), "snd.wav".to_string());
    let doc_with = |loop_attrs: &[(&str, &str)]| {
        let mut instance = instance_element("GSym", Matrix2d::default());
        for (k, v) in loop_attrs {
            instance
                .raw_attrs
                .insert((*k).to_string(), (*v).to_string());
        }
        let mut frame = frame_with(vec![instance], 0, None);
        frame.duration = 3;
        flex_xfl::DomDocument {
            stage: flex_xfl::Stage::default(),
            raw_attrs: std::collections::BTreeMap::new(),
            folders: vec![],
            media: vec![flex_xfl::MediaItem {
                kind: flex_xfl::MediaKind::Sound,
                name: Some("snd.wav".to_string()),
                href: Some("snd.wav".to_string()),
                compression_type: None,
                quality: None,
                raw_attrs: std::collections::BTreeMap::new(),
            }],
            fonts: vec![],
            symbol_includes: vec![],
            timelines: vec![timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame],
            )])],
        }
    };
    let lower = |doc: &flex_xfl::DomDocument, graphic: &flex_xfl::SymbolItem| {
        let symbols: &'static [flex_xfl::SymbolItem] =
            Box::leak(vec![graphic.clone()].into_boxed_slice());
        let wav = wav_pcm16_mono(22050, &[0; 800]);
        let resolver: flex_media::FileResolver<'static> =
            Box::new(move |name: &str| (name == "snd.wav").then(|| wav.clone()));
        let mut lowerer = flex_media::Lowerer::new_with_resolver(symbols, Some(resolver));
        lowerer.document_tags(doc).is_some()
    };
    assert!(
        !lower(&doc_with(&[("loop", "play once")]), &graphic),
        "loop-baked sound symbol gates"
    );
    assert!(
        lower(&doc_with(&[]), &graphic),
        "plain placement keeps the sound"
    );
}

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

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Motion-object tween fitting tests (split from
//! `xfl_tween_detector_test` to keep the file under
//! the layout limit).

use std::collections::{HashMap, HashSet};

use ffdec_lib::flash::xfl::classic_tween_detector::apply_classic_tweens;
use ffdec_lib::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};
use ffdec_lib::flash::xfl::preset_easing::{Family, progress as preset_progress};
use flex_xfl::{ElementKind, Frame, InstanceColor, Matrix2d, RawAttrs, TimelineElement};

fn translate_frame(index: usize, tx: f64) -> Frame {
    Frame {
        index,
        duration: 1,
        tween_type: None,
        label: None,
        script: None,
        sound_envelope: Vec::new(),
        has_morph_hints: false,
        morph_hints: Vec::new(),
        stored_morph: None,
        motion_object: None,
        elements: vec![TimelineElement {
            kind: ElementKind::SymbolInstance,
            library_item_ref: Some("Symbol 1".to_string()),
            name: None,
            color: None,
            bitmap_item_ref: None,
            matrix: Some(Matrix2d {
                tx,
                ..Matrix2d::default()
            }),
            child_names: Vec::new(),
            text_content: None,
            text: None,
            shape: None,
            filters: Vec::new(),
            button_actionscript: None,
            clip_actionscript: None,
            members: Vec::new(),
            raw_attrs: RawAttrs::new(),
        }],
        raw_attrs: RawAttrs::from([("keyMode".to_string(), "9728".to_string())]),
    }
}

// ---- Slice E: motion-object fitting ----

#[test]
fn native_time_map_progress_pins() {
    let quad = NativeTimeMap::new(TimeMapType::Quadratic, 100);
    assert_eq!(quad.progress(0.5), 0.75);
    let dual = NativeTimeMap::new(TimeMapType::DualQuadratic, 100);
    assert_eq!(dual.progress(0.25), 0.375);
    assert_eq!(dual.progress(0.75), 0.625);
    let cubic = NativeTimeMap::new(TimeMapType::Cubic, 50);
    assert_eq!(cubic.progress(0.5), 0.6875);
    let spring = NativeTimeMap::new(TimeMapType::Spring, 1);
    assert_eq!(spring.progress(0.0), 0.0);
}

#[test]
fn preset_easing_pins() {
    assert_eq!(preset_progress(Family::Quad, 0, 0.5), 0.25);
    assert_eq!(preset_progress(Family::Quad, 1, 0.5), 0.75);
    assert_eq!(preset_progress(Family::Cubic, 0, 0.5), 0.125);
    assert_eq!(preset_progress(Family::Bounce, 2, 0.0), 0.0);
    assert_eq!(preset_progress(Family::Elastic, 1, 1.0), 1.0);
}

fn smoothstep_tx(t: f64) -> f64 {
    100.0 * (3.0 * t * t - 2.0 * t * t * t)
}

#[test]
fn smoothstep_translation_recovers_motion_object() {
    let frames: Vec<Frame> = (0..9)
        .map(|i| {
            translate_frame(
                i,
                smoothstep_tx(f64::from(u32::try_from(i).unwrap_or(0)) / 8.0),
            )
        })
        .collect();
    let registration = HashMap::from([("Symbol 1".to_string(), (0.5, 0.5))]);
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 24.0, &registration);
    assert_eq!(applied.len(), 1, "{applied:?}");
    assert_eq!(applied[0].tween_type.as_deref(), Some("motion object"));
    assert_eq!(applied[0].duration, 9);
    let mo = applied[0].motion_object.as_ref().expect("motion payload");
    // Smoothstep is an exact cubic Bezier [0,0,100,100]: the LS cubic
    // fit wins over DualQuadratic (Java fit order), so only the
    // mandatory first TimeMap is emitted.
    assert_eq!(mo.time_maps.len(), 1, "{mo:?}");
    let motion_x = mo
        .properties
        .iter()
        .find(|p| p.id == "Motion_X")
        .expect("Motion_X property");
    assert_eq!(motion_x.time_map_index, None);
    assert_eq!(motion_x.keyframes.len(), 2);
    assert_eq!(motion_x.keyframes[0].anchor, 0.0);
    assert_eq!(motion_x.keyframes[0].next, (8000.0 / 3.0, 0.0));
    assert_eq!(motion_x.keyframes[1].anchor, 100.0);
    assert_eq!(motion_x.keyframes[1].previous, (-(8000.0 / 3.0), 100.0));
    // Writer emission carries the AnimationCore payload.
    let document = flex_xfl::DomDocument {
        stage: flex_xfl::Stage {
            width: 100.0,
            height: 100.0,
            background_color: "#ffffff".to_string(),
            frame_rate: 24.0,
            raw_attrs: RawAttrs::new(),
        },
        raw_attrs: RawAttrs::new(),
        folders: Vec::new(),
        media: Vec::new(),
        fonts: Vec::new(),
        symbol_includes: Vec::new(),
        timelines: vec![flex_xfl::Timeline {
            name: Some("Scene 1".to_string()),
            layers: vec![flex_xfl::Layer {
                name: Some("Layer 1".to_string()),
                layer_type: flex_xfl::LayerType::Normal,
                parent_layer_index: None,
                frames: applied,
                children: Vec::new(),
                raw_attrs: RawAttrs::new(),
            }],
            raw_attrs: RawAttrs::new(),
        }],
    };
    let xml = flex_xfl::write::document_to_xml(&document);
    assert!(xml.contains("<motionObjectXML>"), "{xml}");
    assert!(xml.contains("<AnimationCore"), "{xml}");
    assert!(xml.contains("type=\"Quadratic\""), "{xml}");
    assert!(xml.contains("Motion_X"), "{xml}");
}

#[test]
fn alpha_fade_recovers_alpha_motion() {
    let frames: Vec<Frame> = (0..10)
        .map(|i| {
            let t = f64::from(u32::try_from(i).unwrap_or(0)) / 9.0;
            let basis = (if t < 0.5 { t } else { 1.0 - t }) * (1.0 - 2.0 * t);
            let progress = t + 0.6 * basis;
            let percent = (100.0 * (1.0 - progress)).round();
            let alpha = (percent * 256.0 / 100.0).round() / 256.0;
            let mut frame = translate_frame(i, 0.0);
            frame.elements[0].color = Some(InstanceColor {
                alpha_multiplier: Some(alpha),
                ..InstanceColor::default()
            });
            frame
        })
        .collect();
    let registration = HashMap::from([("Symbol 1".to_string(), (0.0, 0.0))]);
    let applied = apply_classic_tweens(frames, &HashSet::new(), 100, 24.0, &registration);
    assert_eq!(applied.len(), 1, "{applied:?}");
    assert_eq!(applied[0].tween_type.as_deref(), Some("motion object"));
    let mo = applied[0].motion_object.as_ref().expect("motion payload");
    let alpha_prop = mo
        .properties
        .iter()
        .find(|p| p.id == "Alpha_Amount")
        .expect("Alpha_Amount property");
    assert_eq!(alpha_prop.time_map_index, Some(1));
    assert_eq!(mo.time_maps[1].type_name, "DualQuadratic");
    assert!(
        (55..=65).contains(&mo.time_maps[1].strength),
        "recovered strength near the constructed 60: {mo:?}"
    );
}

#[test]
fn compatible_layer_rule_drops_motion_when_classic_present() {
    let mut frames: Vec<Frame> = (0..4)
        .map(|i| translate_frame(i, f64::from(u32::try_from(i).unwrap_or(0)) * 10.0))
        .collect();
    for i in 0..9 {
        let t = f64::from(u32::try_from(i).unwrap_or(0)) / 8.0;
        frames.push(translate_frame(4 + i, smoothstep_tx(t)));
    }
    let starts: HashSet<i32> = HashSet::from([4]);
    let registration = HashMap::from([("Symbol 1".to_string(), (0.5, 0.5))]);
    let applied = apply_classic_tweens(frames, &starts, 100, 24.0, &registration);
    assert!(
        applied
            .iter()
            .any(|f| f.tween_type.as_deref() == Some("motion")),
        "classic span kept: {applied:?}"
    );
    assert!(
        applied
            .iter()
            .all(|f| f.tween_type.as_deref() != Some("motion object")),
        "motion span restored to samples: {applied:?}"
    );
}

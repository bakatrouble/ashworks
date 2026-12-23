// SPDX-License-Identifier: LGPL-3.0-or-later
//! Scene conversion (Java per-scene body of
//! `convertTimelines`, `XFLConverter.java:2962-3300`
//! subset).

use std::collections::BTreeMap;

use ash_xfl::{Frame as XflFrame, Timeline as XflTimeline};
use ash_xfl::{Layer, LayerType, RawAttrs};

use crate::flash::timeline::builder::Timeline;

use super::KEY_MODE_NORMAL;
use super::scene_layers::convert_sound_layers;
use crate::flash::xfl::converter::context::Converter;
use crate::flash::xfl::converter::script::action_script12;
use crate::flash::xfl::converter::script_instance::initclip_script;
use crate::numconv::wrap_usize_u32;

#[expect(
    clippy::cast_possible_truncation,
    reason = "convertTimelines per-scene body with int frame indices"
)]
pub fn convert_scene(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    scene_start: usize,
    scene_end: usize,
    is_main: bool,
    sprite_id: i32,
) -> XflTimeline {
    let frame_count = scene_end + 1 - scene_start;
    let mut layers: Vec<Layer> = Vec::new();
    let mut index = 0_i32;

    // Labels layers (Java convertLabelsLayers).
    layers.extend(convert_label_layers(
        converter,
        timeline,
        scene_start,
        frame_count,
    ));
    index += i32::try_from(layers.len()).unwrap_or(i32::MAX);

    // Script layer (integration points in
    // super::script; omitted while empty).
    if let Some(script_layer) = convert_script_layer(
        converter,
        timeline,
        scene_start,
        scene_end,
        sprite_id,
        is_main,
    ) {
        layers.push(script_layer);
        index += 1;
    }

    super::scene_depth::convert_depth_layers(
        converter,
        timeline,
        scene_start,
        scene_end,
        frame_count,
        &mut layers,
        &mut index,
    );
    if layers.is_empty() {
        let color = converter.next_outline_color();
        layers.push(Layer {
            name: Some("Layer 1".to_string()),
            layer_type: LayerType::Normal,
            parent_layer_index: None,
            frames: vec![empty_frame(0, (frame_count as u32).max(1))],
            children: Vec::new(),
            raw_attrs: RawAttrs::from([
                ("color".to_string(), color),
                ("current".to_string(), "true".to_string()),
                ("isSelected".to_string(), "true".to_string()),
            ]),
        });
    }

    // Sound layers (Java convertSoundLayer).
    layers.extend(convert_sound_layers(
        converter,
        timeline,
        scene_start,
        scene_end,
    ));

    XflTimeline {
        name: None,
        layers,
        raw_attrs: RawAttrs::new(),
    }
}

/// Labels layers of [`convert_scene`] (Java
/// `convertLabelsLayers`).
fn convert_label_layers(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    scene_start: usize,
    frame_count: usize,
) -> Vec<Layer> {
    let mut layers: Vec<Layer> = Vec::new();
    let mut labels_per_frame: Vec<Vec<(String, bool)>> = Vec::new();
    for frame in timeline.frames.iter().skip(scene_start).take(frame_count) {
        let mut labels = Vec::new();
        for (i, label) in frame.labels.iter().enumerate() {
            let anchor = frame.named_anchors.get(i).copied().unwrap_or(false);
            labels.push((label.clone(), anchor));
        }
        labels_per_frame.push(labels);
    }
    let label_layers = labels_per_frame.iter().map(Vec::len).max().unwrap_or(0);
    for lay in 0..label_layers {
        let mut frames: Vec<XflFrame> = Vec::new();
        let mut duration = 0_u32;
        for (i, labels) in labels_per_frame.iter().enumerate() {
            let frame_index = scene_start + i;
            if let Some((label, anchor)) = labels.get(lay) {
                if duration > 0 {
                    frames.push(empty_frame(
                        frame_index - wrap_usize_u32(duration),
                        duration,
                    ));
                }
                let mut raw = RawAttrs::from([
                    ("keyMode".to_string(), KEY_MODE_NORMAL.to_string()),
                    (
                        "labelType".to_string(),
                        if *anchor {
                            "anchor".to_string()
                        } else {
                            "name".to_string()
                        },
                    ),
                ]);
                if *anchor {
                    raw.insert("bookmark".to_string(), "true".to_string());
                }
                frames.push(XflFrame {
                    index: frame_index,
                    duration: 1,
                    tween_type: None,
                    label: Some(label.clone()),
                    script: None,
                    sound_envelope: Vec::new(),
                    has_morph_hints: false,
                    morph_hints: Vec::new(),
                    stored_morph: None,
                    motion_object: None,
                    elements: Vec::new(),
                    raw_attrs: raw,
                });
                duration = 0;
            } else {
                duration += 1;
            }
        }
        let name = if label_layers > 1 {
            format!("Labels Layer {}", lay + 1)
        } else {
            "Labels Layer".to_string()
        };
        let color = converter.next_outline_color();
        layers.push(Layer {
            name: Some(name),
            layer_type: LayerType::Normal,
            parent_layer_index: None,
            frames,
            children: Vec::new(),
            raw_attrs: RawAttrs::from([("color".to_string(), color)]),
        });
    }
    layers
}

pub(super) fn empty_frame(index: usize, duration: u32) -> XflFrame {
    XflFrame {
        index,
        duration: duration.max(1),
        tween_type: None,
        label: None,
        script: None,
        sound_envelope: Vec::new(),
        has_morph_hints: false,
        morph_hints: Vec::new(),
        stored_morph: None,
        motion_object: None,
        elements: Vec::new(),
        raw_attrs: RawAttrs::from([("keyMode".to_string(), KEY_MODE_NORMAL.to_string())]),
    }
}

fn convert_script_layer(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    scene_start: usize,
    scene_end: usize,
    sprite_id: i32,
    is_main: bool,
) -> Option<Layer> {
    // Collect script text per frame: sprite
    // `#initclip` initialization scripts first
    // (Java convertActionScriptLayer seeds its
    // accumulator with the wrapped initclip text,
    // XFLConverter.java:4208-4212, sourced from
    // DoInitAction tags at :4954-4957), then
    // per-frame DoAction scripts (:4225).
    let mut per_frame: BTreeMap<usize, String> = BTreeMap::new();
    let version = converter.swf.version;
    let init_clip = initclip_script(
        converter.swf,
        sprite_id,
        converter.settings.action_deobfuscation_mode(),
    );
    if !init_clip.is_empty() {
        per_frame
            .entry(scene_start)
            .or_default()
            .push_str(&init_clip);
    }
    for (offset, frame) in timeline
        .frames
        .iter()
        .enumerate()
        .skip(scene_start)
        .take(scene_end + 1 - scene_start)
    {
        if !frame.actions.is_empty()
            && let Some(script) = action_script12(
                &frame.actions,
                version,
                converter.settings.action_deobfuscation_mode(),
            )
            && !script.is_empty()
        {
            per_frame.entry(offset).or_default().push_str(&script);
        }
    }
    // AS3 frame scripts (Java getFrameScriptsFromPack
    // merged in tag order at XFLConverter.java:4228-4231).
    super::super::script_as3::merge_as3_frame_scripts(
        converter,
        sprite_id,
        is_main,
        (scene_start, scene_end),
        version,
        &mut per_frame,
    );
    if per_frame.is_empty() {
        return None;
    }
    let color = converter.next_outline_color();
    let mut frames = Vec::new();
    let mut duration = 0_u32;
    let mut script_start: Option<usize> = None;
    for offset in scene_start..=scene_end {
        if let Some(script) = per_frame.get(&offset) {
            if duration > 0
                && let Some(start) = script_start
            {
                frames.push(empty_frame(start, duration));
            }
            let mut frame = empty_frame(offset, 1);
            frame.script = Some(script.clone());
            frames.push(frame);
            duration = 0;
            script_start = Some(offset + 1);
        } else {
            if script_start.is_none() {
                script_start = Some(offset);
            }
            duration += 1;
        }
    }
    Some(Layer {
        name: Some("Script Layer".to_string()),
        layer_type: LayerType::Normal,
        parent_layer_index: None,
        frames,
        children: Vec::new(),
        raw_attrs: RawAttrs::from([("color".to_string(), color)]),
    })
}

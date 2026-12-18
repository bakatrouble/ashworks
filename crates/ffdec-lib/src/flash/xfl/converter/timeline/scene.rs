// SPDX-License-Identifier: LGPL-3.0-or-later
//! Scene conversion (Java per-scene body of
//! `convertTimelines`, `XFLConverter.java:2962-3300`
//! subset).

use std::collections::BTreeMap;

use flex_xfl::{Frame as XflFrame, Timeline as XflTimeline};
use flex_xfl::{Layer, LayerType, RawAttrs};

use crate::flash::timeline::builder::Timeline;

use super::KEY_MODE_NORMAL;
use super::depth::collapse_depth_frames;
use super::scene_layers::convert_sound_layers;
use crate::flash::xfl::converter::context::Converter;

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "mirrors the Java convertTimelines per-scene body with Java int frame indices"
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
                    frames.push(empty_frame(frame_index - duration as usize, duration));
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
        index += 1;
    }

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

    // Depth layers with mask handling (Java
    // maxDepth..0 loop).
    let depths_present: Vec<i32> = {
        let mut set = std::collections::BTreeSet::new();
        for frame in timeline.frames.iter().skip(scene_start).take(frame_count) {
            set.extend(frame.layers.keys().copied());
        }
        set.into_iter().collect()
    };
    let max_depth = depths_present.iter().max().copied().unwrap_or(-1);
    let mut handled_mask_spans: Vec<(i32, usize, usize)> = Vec::new();
    for depth in (0..=max_depth).rev() {
        // Mask spans starting at this depth.
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut span_start: Option<usize> = None;
        for offset in scene_start..=scene_end {
            let state = timeline.frames.get(offset).and_then(|f| f.layer(depth));
            let clipped = state.is_some_and(|s| s.clip_depth > depth);
            match (clipped, span_start) {
                (true, None) => span_start = Some(offset),
                (false, Some(start)) => {
                    spans.push((start, offset - 1));
                    span_start = None;
                }
                _ => {}
            }
        }
        if let Some(start) = span_start {
            spans.push((start, scene_end));
        }
        for (start, end) in &spans {
            if handled_mask_spans.contains(&(depth, *start, *end)) {
                continue;
            }
            handled_mask_spans.push((depth, *start, *end));
            let clip_depth = timeline
                .frames
                .get(*start)
                .and_then(|f| f.layer(depth))
                .map_or(depth, |s| s.clip_depth);
            let color = converter.next_outline_color();
            let mask_layer_index = index;
            let mut raw = RawAttrs::from([
                ("color".to_string(), color),
                ("locked".to_string(), "true".to_string()),
            ]);
            let _ = &mut raw;
            layers.push(Layer {
                name: Some(format!("Layer {}", index + 1)),
                layer_type: LayerType::Mask,
                parent_layer_index: None,
                frames: collapse_depth_frames(converter, timeline, depth, *start..=*end),
                children: Vec::new(),
                raw_attrs: raw,
            });
            index += 1;
            // Masked depths inside the span.
            for nd in (depth + 1..clip_depth).rev() {
                let color = converter.next_outline_color();
                let frames = collapse_depth_frames(converter, timeline, nd, *start..=*end);
                if frames.is_empty() || frames.iter().all(|f| f.elements.is_empty()) {
                    continue;
                }
                layers.push(Layer {
                    name: Some(format!("Layer {}", index + 1)),
                    layer_type: LayerType::Masked,
                    parent_layer_index: Some(mask_layer_index),
                    frames,
                    children: Vec::new(),
                    raw_attrs: RawAttrs::from([
                        ("color".to_string(), color),
                        ("locked".to_string(), "true".to_string()),
                    ]),
                });
                index += 1;
            }
            // Java guarantees at least one masked layer.
            if index == mask_layer_index + 1 {
                let color = converter.next_outline_color();
                layers.push(Layer {
                    name: Some(format!("Layer {}", index + 1)),
                    layer_type: LayerType::Masked,
                    parent_layer_index: Some(mask_layer_index),
                    frames: vec![empty_frame(0, (end + 1) as u32)],
                    children: Vec::new(),
                    raw_attrs: RawAttrs::from([
                        ("color".to_string(), color),
                        ("locked".to_string(), "true".to_string()),
                    ]),
                });
                index += 1;
            }
        }
        // Ordinary layer for remaining frames:
        // approximate Java depthToFrames by
        // skipping frames covered by mask spans
        // at this depth (masked content) — the
        // mask's own depth layer is already
        // emitted above for its spans; frames
        // outside spans use the full range.
        let frames = collapse_depth_frames(converter, timeline, depth, scene_start..=scene_end);
        if (frames.is_empty() || frames.iter().all(|f| f.elements.is_empty())) && spans.is_empty() {
            continue;
        }
        let color = converter.next_outline_color();
        let mut raw = RawAttrs::from([("color".to_string(), color)]);
        if depth == 1 {
            raw.insert("current".to_string(), "true".to_string());
            raw.insert("isSelected".to_string(), "true".to_string());
        }
        // Depths inside a mask span whose layer
        // was already emitted as masked are
        // skipped by Java's depthToFrames
        // clearing; detect via handled spans:
        let covered_by_mask = handled_mask_spans.iter().any(|(mask_depth, start, end)| {
            let clip = timeline
                .frames
                .get(*start)
                .and_then(|f| f.layer(*mask_depth))
                .map_or(*mask_depth, |s| s.clip_depth);
            depth > *mask_depth && depth < clip && *start <= scene_end && *end >= scene_start
        });
        if covered_by_mask && !spans.is_empty() {
            continue;
        }
        layers.push(Layer {
            name: Some(format!("Layer {}", index + 1)),
            layer_type: LayerType::Normal,
            parent_layer_index: None,
            frames,
            children: Vec::new(),
            raw_attrs: raw,
        });
        index += 1;
    }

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
    let init_clip = crate::flash::xfl::converter::script_instance::initclip_script(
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
            && let Some(script) = crate::flash::xfl::converter::script::action_script12(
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

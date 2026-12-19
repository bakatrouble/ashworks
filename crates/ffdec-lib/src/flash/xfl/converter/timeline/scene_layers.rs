// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound/script layers and scene list
//! conversion (Java `convertSoundLayer` +
//! `convertTimelines` scene walk subset).

use flex_xfl::{Frame as XflFrame, Timeline as XflTimeline};
use flex_xfl::{Layer, LayerType, RawAttrs, SoundEnvelopePoint};

use crate::flash::timeline::builder::Timeline;

use super::KEY_MODE_NORMAL;
use super::scene::{convert_scene, empty_frame};
use crate::flash::xfl::converter::context::Converter;

#[expect(
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "mirrors the Java convertSoundLayer with Java int frame indices"
)]
pub(super) fn convert_sound_layers(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    scene_start: usize,
    scene_end: usize,
) -> Vec<Layer> {
    let mut layers = Vec::new();
    let mut sound_layer_index = 0;
    let frame_count = scene_end + 1 - scene_start;
    // Stream ranges for this container.
    if let Some(ranges) = timeline.sound_stream_ranges.get(&timeline.id) {
        for range in ranges {
            let stream_start = range.start_frame;
            if stream_start < scene_start as i32
                || stream_start >= (scene_start + frame_count) as i32
            {
                continue;
            }
            let start = (stream_start as usize) - scene_start;
            let sound_name = stream_range_name(range);
            if !converter.files.iter().any(|(name, _)| name == &sound_name) {
                continue;
            }
            let mut frames = Vec::new();
            if start != 0 {
                frames.push(empty_frame(0, start as u32));
            }
            let mut raw = RawAttrs::from([
                ("keyMode".to_string(), KEY_MODE_NORMAL.to_string()),
                ("soundName".to_string(), sound_name),
                ("soundSync".to_string(), "stream".to_string()),
            ]);
            let _ = &mut raw;
            frames.push(XflFrame {
                index: scene_start + start,
                duration: (frame_count - start) as u32,
                tween_type: None,
                label: None,
                script: None,
                sound_envelope: vec![SoundEnvelopePoint {
                    mark44: None,
                    level0: Some(32768.0),
                    level1: Some(32768.0),
                    raw_attrs: RawAttrs::new(),
                }],
                has_morph_hints: false,
                morph_hints: Vec::new(),
                stored_morph: None,
                motion_object: None,
                elements: Vec::new(),
                raw_attrs: raw,
            });
            let color = converter.next_outline_color();
            layers.push(Layer {
                name: Some(format!("Sound Layer {sound_layer_index}")),
                layer_type: LayerType::Normal,
                parent_layer_index: None,
                frames,
                children: Vec::new(),
                raw_attrs: RawAttrs::from([("color".to_string(), color)]),
            });
            sound_layer_index += 1;
        }
    }
    // Start sounds per frame.
    for (offset, frame) in timeline
        .frames
        .iter()
        .enumerate()
        .skip(scene_start)
        .take(frame_count)
    {
        for (i, sound_id) in frame.sounds.iter().enumerate() {
            let resolved_id = if *sound_id == -1 {
                match frame.sound_classes.get(i).and_then(|c| c.as_deref()) {
                    Some(class) => converter
                        .swf
                        .get_character_by_class(class)
                        .and_then(crate::flash::xfl::converter::character::character_id)
                        .unwrap_or(-1),
                    None => -1,
                }
            } else {
                *sound_id
            };
            if resolved_id == -1 {
                continue;
            }
            let Some(info) = frame.sound_infos.get(i) else {
                continue;
            };
            let (attrs, envelope) = crate::flash::xfl::converter::media::sound_usage_attrs(
                converter,
                resolved_id,
                info,
            );
            let sound_name = attrs.get("soundName").cloned().unwrap_or_default();
            if !converter.files.iter().any(|(name, _)| name == &sound_name) {
                continue;
            }
            let start = offset - scene_start;
            let mut frames = Vec::new();
            if start != 0 {
                frames.push(empty_frame(0, start as u32));
            }
            let mut raw = RawAttrs::from([("keyMode".to_string(), KEY_MODE_NORMAL.to_string())]);
            raw.extend(attrs);
            frames.push(XflFrame {
                index: offset,
                duration: (frame_count - start) as u32,
                tween_type: None,
                label: None,
                script: None,
                sound_envelope: envelope,
                has_morph_hints: false,
                morph_hints: Vec::new(),
                stored_morph: None,
                motion_object: None,
                elements: Vec::new(),
                raw_attrs: raw,
            });
            let color = converter.next_outline_color();
            layers.push(Layer {
                name: Some(format!("Sound Layer {sound_layer_index}")),
                layer_type: LayerType::Normal,
                parent_layer_index: None,
                frames,
                children: Vec::new(),
                raw_attrs: RawAttrs::from([("color".to_string(), color)]),
            });
            sound_layer_index += 1;
        }
    }
    layers
}

fn stream_range_name(
    range: &crate::flash::timeline::sound_stream_range::SoundStreamFrameRange,
) -> String {
    // Java: head.getFlaExportName() + "_" +
    // (startFrame+1) + "-" + (endFrame+1) +
    // "." + exportFormat lowercase. The head
    // export name is "sound" + head character id.
    let format = range.blocks.first().map_or("wav", |_| "wav");
    let _ = format;
    format!(
        "sound{}_{}-{}",
        range.head_character_id,
        range.start_frame + 1,
        range.end_frame + 1
    )
}

/// Convert a timeline into scene timelines
/// (Java `convertTimelines` scene split;
/// sprites produce a single scene timeline).
#[expect(
    clippy::similar_names,
    reason = "scene start/end pairs mirror the Java scene records"
)]
pub fn convert_timeline_scenes(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    is_main: bool,
    sprite_id: i32,
    sprite_name: Option<&str>,
) -> Vec<XflTimeline> {
    if timeline.frames.is_empty() {
        return vec![XflTimeline {
            name: sprite_name.map(str::to_string),
            layers: Vec::new(),
            raw_attrs: RawAttrs::new(),
        }];
    }
    let last = timeline.frames.len() - 1;
    let scenes: Vec<(usize, usize, String)> = if is_main && !timeline.scenes.is_empty() {
        timeline
            .scenes
            .iter()
            .map(|scene| {
                let start = usize::try_from(scene.start_frame).unwrap_or(0).min(last);
                let end = usize::try_from(
                    scene
                        .end_frame
                        .clamp(0, i32::try_from(last).unwrap_or(i32::MAX)),
                )
                .unwrap_or(0);
                (start, end.max(start), scene.name.clone())
            })
            .collect()
    } else {
        vec![(
            0,
            last,
            sprite_name.map_or_else(
                || "Scene 1".to_string(),
                |name| name.rsplit('/').next().unwrap_or(name).to_string(),
            ),
        )]
    };
    scenes
        .into_iter()
        .map(|(start, end, name)| {
            let mut converted = convert_scene(converter, timeline, start, end, is_main, sprite_id);
            converted.name = Some(name);
            converted
        })
        .collect()
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound/script layers and scene list
//! conversion (Java `convertSoundLayer` +
//! `convertTimelines` scene walk subset).

use ash_xfl::{Frame as XflFrame, Timeline as XflTimeline};
use ash_xfl::{Layer, LayerType, RawAttrs, SoundEnvelopePoint};

use crate::flash::timeline::builder::Timeline;
use crate::flash::timeline::frame::Frame;

use super::KEY_MODE_NORMAL;
use super::scene::{convert_scene, empty_frame};
use crate::flash::timeline::sound_stream_range::SoundStreamFrameRange;
use crate::flash::xfl::converter::character::character_id;
use crate::flash::xfl::converter::context::Converter;
use crate::flash::xfl::converter::media::sound_usage_attrs;
use crate::numconv::wrap_i32_usize;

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
            if let Some(layer) = convert_one_sound_layer(
                converter,
                scene_start,
                frame_count,
                sound_layer_index,
                SoundLayerSource::Stream(range),
            ) {
                layers.push(layer);
                sound_layer_index += 1;
            }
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
        for i in 0..frame.sounds.len() {
            if let Some(layer) = convert_one_sound_layer(
                converter,
                scene_start,
                frame_count,
                sound_layer_index,
                SoundLayerSource::Start(frame, i, offset),
            ) {
                layers.push(layer);
                sound_layer_index += 1;
            }
        }
    }
    layers
}

/// Source of one sound layer in
/// [`convert_one_sound_layer`].
#[derive(Clone, Copy)]
enum SoundLayerSource<'a> {
    Stream(&'a SoundStreamFrameRange),
    Start(&'a Frame, usize, usize),
}

/// One sound layer of [`convert_sound_layers`].
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "convertSoundLayer with int frame indices"
)]
fn convert_one_sound_layer(
    converter: &mut Converter<'_>,
    scene_start: usize,
    frame_count: usize,
    sound_layer_index: i32,
    source: SoundLayerSource<'_>,
) -> Option<Layer> {
    match source {
        SoundLayerSource::Stream(range) => {
            let stream_start = range.start_frame;
            if stream_start < wrap_i32_usize(scene_start)
                || stream_start >= wrap_i32_usize(scene_start + frame_count)
            {
                return None;
            }
            let start = (stream_start as usize) - scene_start;
            let sound_name = stream_range_name(range);
            if !converter.files.iter().any(|(name, _)| name == &sound_name) {
                return None;
            }
            let mut frames = Vec::new();
            if start != 0 {
                frames.push(empty_frame(0, start as u32));
            }
            let raw = RawAttrs::from([
                ("keyMode".to_string(), KEY_MODE_NORMAL.to_string()),
                ("soundName".to_string(), sound_name),
                ("soundSync".to_string(), "stream".to_string()),
            ]);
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
            Some(sound_layer(sound_layer_index, frames, color))
        }
        SoundLayerSource::Start(frame, i, offset) => {
            let sound_id = frame.sounds[i];
            let resolved_id = if sound_id == -1 {
                match frame.sound_classes.get(i).and_then(|c| c.as_deref()) {
                    Some(class) => converter
                        .swf
                        .get_character_by_class(class)
                        .and_then(character_id)
                        .unwrap_or(-1),
                    None => -1,
                }
            } else {
                sound_id
            };
            if resolved_id == -1 {
                return None;
            }
            let info = frame.sound_infos.get(i)?;
            let (attrs, envelope) = sound_usage_attrs(converter, resolved_id, info);
            let sound_name = attrs.get("soundName").cloned().unwrap_or_default();
            if !converter.files.iter().any(|(name, _)| name == &sound_name) {
                return None;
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
            Some(sound_layer(sound_layer_index, frames, color))
        }
    }
}

/// One named sound layer of
/// [`convert_one_sound_layer`].
fn sound_layer(sound_layer_index: i32, frames: Vec<XflFrame>, color: String) -> Layer {
    Layer {
        name: Some(format!("Sound Layer {sound_layer_index}")),
        layer_type: LayerType::Normal,
        parent_layer_index: None,
        frames,
        children: Vec::new(),
        raw_attrs: RawAttrs::from([("color".to_string(), color)]),
    }
}

fn stream_range_name(range: &SoundStreamFrameRange) -> String {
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
            let mut scene_value =
                convert_scene(converter, timeline, start, end, is_main, sprite_id);
            scene_value.name = Some(name);
            scene_value
        })
        .collect()
}

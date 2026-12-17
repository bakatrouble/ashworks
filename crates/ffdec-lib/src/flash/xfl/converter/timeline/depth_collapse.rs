// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-depth frame collapse into keyframes
//! (Java `convertFrames` duration logic) plus
//! shape/classic/motion tween application.

use flex_xfl::Frame as XflFrame;
use flex_xfl::{RawAttrs, TimelineElement};

use crate::flash::timeline::builder::Timeline;

use super::KEY_MODE_NORMAL;
use super::depth::{character_bounds, depth_elements};
use crate::flash::xfl::converter::context::Converter;

fn is_instance_start(timeline: &Timeline, frame_index: usize, depth: i32) -> bool {
    if frame_index == 0 {
        return true;
    }
    let Some(state) = timeline
        .frames
        .get(frame_index)
        .and_then(|frame| frame.layer(depth))
    else {
        return false;
    };
    if state.key {
        return true;
    }
    let previous = timeline
        .frames
        .get(frame_index - 1)
        .and_then(|frame| frame.layer(depth));
    match previous {
        None => true,
        Some(prev) => prev.instance_id != state.instance_id,
    }
}

/// Collapse per-frame elements into keyframes (Java `convertFrames` duration logic).
#[allow(
    clippy::too_many_lines,
    reason = "mirrors the Java per-depth frame collapse plus tween wiring"
)]
pub(super) fn collapse_depth_frames(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    depth: i32,
    frame_range: std::ops::RangeInclusive<usize>,
) -> Vec<XflFrame> {
    let mut frames: Vec<XflFrame> = Vec::new();
    let mut instance_starts: std::collections::HashSet<i32> = std::collections::HashSet::new();
    let mut registration_points: std::collections::HashMap<String, (f64, f64)> =
        std::collections::HashMap::new();
    let mut morph_samples: std::collections::BTreeMap<
        usize,
        crate::flash::xfl::morph_shape_tween::MorphSample,
    > = std::collections::BTreeMap::new();
    let mut last_tween_instance: Option<i64> = None;
    let mut last_elements: Vec<TimelineElement> = Vec::new();
    let mut last_index: Option<usize> = None;
    let mut duration = 0_u32;
    let push_frame = |frames: &mut Vec<XflFrame>,
                      index: usize,
                      duration: u32,
                      elements: Vec<TimelineElement>| {
        frames.push(XflFrame {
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
            elements,
            raw_attrs: RawAttrs::from([("keyMode".to_string(), KEY_MODE_NORMAL.to_string())]),
        });
    };
    for offset in frame_range.clone() {
        let elements = timeline
            .frames
            .get(offset)
            .and_then(|frame| frame.layer(depth))
            .map_or_else(Vec::new, |state| depth_elements(converter, state));
        // Morph pose sample for shape-tween detection (Java
        // `MorphShapeTween.sample` in convertFrames); wrapped
        // morphs convert as library symbols instead.
        if let Some(state) = timeline
            .frames
            .get(offset)
            .and_then(|frame| frame.layer(depth))
            && state.character_id > 0
            && !converter.morph_symbols.contains(state.character_id)
            && converter
                .swf
                .get_character(state.character_id)
                .is_some_and(crate::flash::xfl::converter::character::is_morph_shape)
            && let Some(sample) = crate::flash::xfl::morph_shape_tween::sample(
                converter,
                state.character_id,
                state.ratio,
                &state.matrix.clone().unwrap_or_default(),
                &elements,
            )
        {
            morph_samples.insert(offset, sample);
        }
        let start = is_instance_start(timeline, offset - *frame_range.start(), depth);
        // Tween instance starts follow Java
        // `newInstance` (instanceId change), not
        // every key placement: a move placement
        // keeps the same instance.
        let current_instance = timeline
            .frames
            .get(offset)
            .and_then(|frame| frame.layer(depth))
            .map(|state| state.instance_id);
        if current_instance.is_some() && current_instance != last_tween_instance {
            instance_starts.insert(i32::try_from(offset).unwrap_or(i32::MAX));
            last_tween_instance = current_instance;
            // Registration point for motion fitting (Java
            // `registrationPoints`, XFLConverter.java:770-775):
            // (-Xmin/width, -Ymin/height), 0 on a zero extent.
            if let Some(state) = timeline
                .frames
                .get(offset)
                .and_then(|frame| frame.layer(depth))
                && state.character_id > 0
            {
                let char_id = state.character_id;
                let name = converter.symbol_name(char_id, "Symbol");
                let mut visited = std::collections::HashSet::new();
                if let Some((x_min, y_min, x_max, y_max)) =
                    character_bounds(converter, char_id, &mut visited)
                {
                    let width = x_max - x_min;
                    let height = y_max - y_min;
                    let point = (
                        if width == 0 {
                            0.0
                        } else {
                            -f64::from(x_min) / f64::from(width)
                        },
                        if height == 0 {
                            0.0
                        } else {
                            -f64::from(y_min) / f64::from(height)
                        },
                    );
                    registration_points.entry(name).or_insert(point);
                }
            }
        }
        if let Some(prev_index) = last_index {
            if elements != last_elements || start {
                push_frame(
                    &mut frames,
                    prev_index,
                    duration,
                    std::mem::take(&mut last_elements),
                );
                last_index = Some(offset);
                duration = 1;
            } else {
                duration += 1;
            }
        } else {
            last_index = Some(offset);
            duration = 1;
        }
        last_elements = elements;
    }
    if let Some(prev_index) = last_index {
        push_frame(&mut frames, prev_index, duration, last_elements);
    }
    // Shape-tween recovery runs before classic/motion
    // detection on the same frames (Java order,
    // XFLConverter.java:3283-3288).
    let frames = crate::flash::xfl::morph_shape_tween_apply::apply_shape_tweens(
        frames,
        &morph_samples,
        &instance_starts,
    );
    // Classic/motion recovery over the collapsed samples.
    crate::flash::xfl::classic_tween_detector::apply_classic_tweens(
        frames,
        &instance_starts,
        converter.settings.tween_detection_quality,
        f64::from(converter.swf.frame_rate),
        &registration_points,
    )
}

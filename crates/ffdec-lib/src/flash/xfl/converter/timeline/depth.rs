// SPDX-License-Identifier: LGPL-3.0-or-later
//! Depth-state element conversion (Java
//! `convertSymbolInstance` / frame depth
//! collapse, `XFLConverter.java:4203-4438` subset).

use flex_xfl::Frame as XflFrame;
use flex_xfl::{ElementKind, RawAttrs, TimelineElement};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::timeline::builder::Timeline;
use crate::flash::timeline::depth_state::DepthState;
use crate::flash::types::matrix::Matrix;

use super::morph::morph_elements;
use super::{KEY_MODE_NORMAL, instance_color_from_transform, shape_element};
use super::{image_instance_element, symbol_instance_element, video_instance_element};
use crate::flash::xfl::converter::context::Converter;
use crate::flash::xfl::converter::filter_convert::convert_filters;
use crate::flash::xfl::converter::shape::{identity_matrix, matrix_to_2d};

pub(super) fn sprite_rect_wh(
    converter: &Converter<'_>,
    sprite: &crate::flash::tags::define_sprite_tag::DefineSpriteTag,
) -> (f64, f64) {
    // Java DefineSpriteTag.getRect(): union of
    // placed character bounds over the sprite
    // timeline (SpriteTag.getRect).
    let timeline =
        crate::flash::timeline::build_timeline(converter.swf, &sprite.sub_tags, sprite.sprite_id);
    let mut bounds: Option<(i32, i32, i32, i32)> = None;
    let mut visited = std::collections::HashSet::from([sprite.sprite_id]);
    for frame in &timeline.frames {
        for state in frame.layers.values() {
            let Some(rect) = character_bounds(converter, state.character_id, &mut visited) else {
                continue;
            };
            let matrix = state.matrix.clone().unwrap_or_default();
            let corners = [
                matrix.apply_point((rect.0, rect.1)),
                matrix.apply_point((rect.2, rect.1)),
                matrix.apply_point((rect.0, rect.3)),
                matrix.apply_point((rect.2, rect.3)),
            ];
            for (cx, cy) in corners {
                bounds = Some(match bounds {
                    None => (cx, cy, cx, cy),
                    Some((x0, y0, x1, y1)) => (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy)),
                });
            }
        }
    }
    match bounds {
        Some((x0, y0, x1, y1)) => (f64::from(x1 - x0), f64::from(y1 - y0)),
        None => (0.0, 0.0),
    }
}

fn character_bounds(
    converter: &Converter<'_>,
    character_id: i32,
    visited: &mut std::collections::HashSet<i32>,
) -> Option<(i32, i32, i32, i32)> {
    let tag = converter.swf.get_character(character_id)?;
    let rect_of = |r: &crate::flash::types::rect::Rect| Some((r.x_min, r.y_min, r.x_max, r.y_max));
    match tag {
        ResolvedTag::DefineShape(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineShape2(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineShape3(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineShape4(t) => rect_of(&t.shape_bounds),
        ResolvedTag::DefineMorphShape(t) => rect_of(&t.start_bounds),
        ResolvedTag::DefineMorphShape2(t) => rect_of(&t.start_bounds),
        ResolvedTag::DefineText(t) => rect_of(&t.text_bounds),
        ResolvedTag::DefineText2(t) => rect_of(&t.text_bounds),
        ResolvedTag::DefineEditText(t) => rect_of(&t.bounds),
        ResolvedTag::DefineVideoStream(t) => Some((0, 0, t.width * 20, t.height * 20)),
        ResolvedTag::DefineBitsLossless(t) => {
            Some((0, 0, t.bitmap_width * 20, t.bitmap_height * 20))
        }
        ResolvedTag::DefineBitsLossless2(t) => {
            Some((0, 0, t.bitmap_width * 20, t.bitmap_height * 20))
        }
        ResolvedTag::DefineSprite(sprite) => {
            if !visited.insert(character_id) {
                return None;
            }
            let timeline = crate::flash::timeline::build_timeline(
                converter.swf,
                &sprite.sub_tags,
                sprite.sprite_id,
            );
            let mut bounds: Option<(i32, i32, i32, i32)> = None;
            for frame in &timeline.frames {
                for state in frame.layers.values() {
                    let Some(rect) = character_bounds(converter, state.character_id, visited)
                    else {
                        continue;
                    };
                    let matrix = state.matrix.clone().unwrap_or_default();
                    for (cx, cy) in [
                        matrix.apply_point((rect.0, rect.1)),
                        matrix.apply_point((rect.2, rect.1)),
                        matrix.apply_point((rect.0, rect.3)),
                        matrix.apply_point((rect.2, rect.3)),
                    ] {
                        bounds = Some(match bounds {
                            None => (cx, cy, cx, cy),
                            Some((x0, y0, x1, y1)) => {
                                (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy))
                            }
                        });
                    }
                }
            }
            bounds
        }
        _ => None,
    }
}

pub(super) fn shape_elements(
    converter: &mut Converter<'_>,
    character_id: i32,
    mat: &Matrix,
    small: bool,
) -> Vec<TimelineElement> {
    let Some(tag) = converter.swf.get_character(character_id).cloned() else {
        return Vec::new();
    };
    let Some((records, fills, strokes)) = crate::flash::xfl::converter::shape::shape_parts(&tag)
    else {
        return Vec::new();
    };
    let planes = crate::flash::xfl::converter::shape::convert_shape_planes(
        converter,
        mat,
        crate::flash::xfl::converter::character::shape_num(&tag),
        &records,
        &fills,
        &strokes,
        false,
        small,
    );
    planes
        .into_iter()
        .map(|plane| shape_element(plane.interior))
        .collect()
}

pub(super) fn depth_elements(
    converter: &mut Converter<'_>,
    state: &DepthState,
) -> Vec<TimelineElement> {
    let character_id = if state.character_id == -1 {
        match &state.class_name {
            Some(class) => converter
                .swf
                .get_character_by_class(class)
                .and_then(crate::flash::xfl::converter::character::character_id)
                .unwrap_or(-1),
            None => -1,
        }
    } else {
        state.character_id
    };
    if character_id == -1 {
        return Vec::new();
    }
    let Some(tag) = converter.swf.get_character(character_id).cloned() else {
        // Undefined character id (invalid SWF):
        // keep the placement visible as a symbol
        // instance placeholder (pre-existing port
        // export behavior).
        let mat = state.matrix.clone().unwrap_or_default();
        return vec![TimelineElement {
            kind: ElementKind::SymbolInstance,
            library_item_ref: Some(converter.symbol_name(character_id, "Symbol")),
            name: state.instance_name.clone(),
            color: None,
            bitmap_item_ref: None,
            matrix: Some(matrix_to_2d(&mat)),
            child_names: Vec::new(),
            text_content: None,
            text: None,
            shape: None,
            filters: Vec::new(),
            members: Vec::new(),
            raw_attrs: RawAttrs::new(),
        }];
    };
    let mat = state.matrix.clone().unwrap_or_default();
    let identity = identity_matrix();
    let _ = identity;
    if crate::flash::xfl::converter::character::is_shape(&tag)
        && converter.non_library_shapes.contains(&character_id)
    {
        return shape_elements(converter, character_id, &mat, false);
    }
    if crate::flash::xfl::converter::character::is_morph_shape(&tag) {
        let ratio = if state.ratio == -1 { 0 } else { state.ratio };
        return morph_elements(converter, character_id, &mat, ratio);
    }
    if crate::flash::xfl::converter::character::is_text(&tag) {
        let filters: Vec<Option<crate::flash::types::filters::filter::Filter>> =
            state.filters.clone();
        return crate::flash::xfl::converter::text::convert_text_element(
            converter,
            character_id,
            &mat,
            &filters,
            state.instance_name.as_deref(),
        )
        .into_iter()
        .collect();
    }
    if matches!(tag, ResolvedTag::DefineVideoStream(_)) {
        return video_instance_element(
            converter,
            character_id,
            state.instance_name.as_deref(),
            &mat,
        )
        .into_iter()
        .collect();
    }
    if crate::flash::xfl::converter::character::is_image(&tag) {
        return vec![image_instance_element(
            converter,
            character_id,
            state.instance_name.as_deref(),
            &mat,
        )];
    }
    let small = crate::flash::xfl::converter::character::is_shape(&tag)
        && converter.small_shapes.contains(&character_id);
    vec![symbol_instance_element(
        converter,
        character_id,
        &tag,
        state.instance_name.as_deref(),
        Some(&mat),
        state
            .color_trans_form
            .as_ref()
            .map(instance_color_from_transform),
        state.cache_as_bitmap(),
        state.blend_mode,
        convert_filters(&state.filters),
        state.is_visible,
        small,
    )]
}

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
    // Classic-tween recovery over the collapsed
    // samples (Java `ClassicTweenDetector.detect`
    // in `convertFrames`, XFLConverter.java:3285;
    // motion-object fitting deferred).
    crate::flash::xfl::classic_tween_detector::apply_classic_tweens(
        frames,
        &instance_starts,
        converter.settings.tween_detection_quality,
        f64::from(converter.swf.frame_rate),
        &registration_points,
    )
}

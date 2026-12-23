// SPDX-License-Identifier: LGPL-3.0-or-later
//! Button conversion (Java `convertSymbols`
//! ButtonTag branch, `XFLConverter.java:2037-2215`):
//! four-state button timelines with a sound
//! layer when a DefineButtonSound exists.

use ash_xfl::{
    Frame as XflFrame, Layer, LayerType, RawAttrs, Timeline as XflTimeline, TimelineElement,
};

use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::button_record::ButtonRecord;
use crate::flash::types::matrix::Matrix;

use super::context::Converter;
use super::filter_convert::convert_filters;
use super::timeline::{
    KEY_MODE_NORMAL, SymbolInstanceElementInputs, SymbolInstanceElementOutputs, button_color,
    image_instance_element, symbol_instance_element, video_instance_element,
};
use crate::flash::types::filters::filter::Filter;

fn record_state(record: &ButtonRecord, state: usize) -> bool {
    match state {
        1 => record.button_state_up,
        2 => record.button_state_over,
        3 => record.button_state_down,
        _ => record.button_state_hit_test,
    }
}

fn record_elements(
    converter: &mut Converter<'_>,
    character_id: i32,
    matrix: &Matrix,
    color: Option<ash_xfl::InstanceColor>,
    blend_mode: i32,
    swf_filters: &[Option<Filter>],
) -> Vec<TimelineElement> {
    let filters = convert_filters(swf_filters);
    let Some(tag) = converter.swf.get_character(character_id).cloned() else {
        return Vec::new();
    };
    if super::character::is_shape(&tag) && converter.non_library_shapes.contains(&character_id) {
        return super::timeline::shape_elements_pub(converter, character_id, matrix, false);
    }
    if super::character::is_morph_shape(&tag) {
        // HIT-test morphs use the start pose
        // shape (Java getStartShapeTag branch):
        // approximated by the ratio-0 pose.
        return super::timeline::morph_elements_pub(converter, character_id, matrix, 0);
    }
    if super::character::is_text(&tag) {
        return super::text::convert_text_element(
            converter,
            character_id,
            matrix,
            swf_filters,
            None,
        )
        .into_iter()
        .collect();
    }
    if matches!(tag, ResolvedTag::DefineVideoStream(_)) {
        return video_instance_element(converter, character_id, None, matrix)
            .into_iter()
            .collect();
    }
    if super::character::is_image(&tag) {
        return vec![image_instance_element(
            converter,
            character_id,
            None,
            matrix,
        )];
    }
    vec![symbol_instance_element(
        true,
        false,
        None,
        &SymbolInstanceElementInputs {
            character_id,
            tag: &tag,
            name: None,
            matrix: Some(matrix),
            color,
            cache_as_bitmap: false,
            blend_mode,
            filters,
        },
        &mut SymbolInstanceElementOutputs { converter },
    )]
}

fn empty_button_frame(index: usize, duration: u32) -> XflFrame {
    XflFrame {
        index,
        duration,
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

/// Convert a button character into its
/// timeline (Java ButtonTag branch).
pub fn convert_button_timeline(
    converter: &mut Converter<'_>,
    character_id: i32,
    button_name: &str,
) -> Option<XflTimeline> {
    let tag = converter.swf.get_character(character_id)?.clone();
    let (records, is_button2, track_as_menu) = match &tag {
        ResolvedTag::DefineButton(t) => (t.characters.clone(), false, false),
        ResolvedTag::DefineButton2(t) => (t.characters.clone(), true, t.track_as_menu),
        _ => return None,
    };
    let _ = track_as_menu;
    let mut layers: Vec<Layer> = Vec::new();
    let mut sound_layer_offset = 0_i32;

    if let Some(sound_layer) = button_sound_layer(converter, character_id) {
        sound_layer_offset = 1;
        layers.push(sound_layer);
    }

    let max_depth = records.iter().map(|r| r.place_depth).max().unwrap_or(0);
    for depth in (1..=max_depth).rev() {
        let layer_number = max_depth - depth + 1 + sound_layer_offset;
        let mut raw = RawAttrs::from([("color".to_string(), converter.next_outline_color())]);
        if depth == 1 {
            raw.insert("current".to_string(), "true".to_string());
            raw.insert("isSelected".to_string(), "true".to_string());
        }
        let mut frames: Vec<XflFrame> = Vec::new();
        let mut last_frame = 0_usize;
        let mut state = 1_usize;
        while state <= 4 {
            for record in &records {
                if record.place_depth != depth {
                    continue;
                }
                // Run length of consecutive
                // states this record is present.
                let mut duration = 0_usize;
                while state + duration <= 4 && record_state(record, state + duration) {
                    duration += 1;
                }
                if duration == 0 {
                    continue;
                }
                if !converter.has_character(record.character_id) {
                    continue;
                }
                let color = if is_button2 {
                    record.color_transform.as_ref().map(button_color)
                } else {
                    None
                };
                let blend_mode = if record.button_has_blend_mode {
                    record.blend_mode
                } else {
                    0
                };
                let swf_filters: &[Option<Filter>] = if record.button_has_filter_list {
                    record.filter_list.as_deref().unwrap_or(&[])
                } else {
                    &[]
                };
                let elements = record_elements(
                    converter,
                    record.character_id,
                    &record.place_matrix,
                    color,
                    blend_mode,
                    swf_filters,
                );
                let empty_duration = state.saturating_sub(last_frame + 1);
                last_frame = state + duration - 1;
                if empty_duration > 0 {
                    frames.push(empty_button_frame(
                        state - empty_duration,
                        u32::try_from(empty_duration).unwrap_or(u32::MAX),
                    ));
                }
                let mut frame =
                    empty_button_frame(state, u32::try_from(duration).unwrap_or(u32::MAX));
                frame.elements = elements;
                frames.push(frame);
                state += duration - 1;
            }
            state += 1;
        }
        layers.push(Layer {
            name: Some(format!("Layer {layer_number}")),
            layer_type: LayerType::Normal,
            parent_layer_index: None,
            frames,
            children: Vec::new(),
            raw_attrs: raw,
        });
    }
    let timeline = XflTimeline {
        name: Some(
            button_name
                .rsplit('/')
                .next()
                .unwrap_or(button_name)
                .to_string(),
        ),
        layers,
        raw_attrs: RawAttrs::from([("currentFrame".to_string(), "0".to_string())]),
    };
    Some(timeline)
}

fn button_sound_layer(converter: &mut Converter<'_>, character_id: i32) -> Option<Layer> {
    // Java lines 2055-2091.
    let sound = converter
        .swf
        .tags
        .iter()
        .find_map(|candidate| match candidate {
            ResolvedTag::DefineButtonSound(s) if s.button_id == character_id => Some(s.clone()),
            _ => None,
        })?;
    let mut frames = Vec::new();
    let sounds = [
        (sound.button_sound_char0, &sound.button_sound_info0),
        (sound.button_sound_char1, &sound.button_sound_info1),
        (sound.button_sound_char2, &sound.button_sound_info2),
        (sound.button_sound_char3, &sound.button_sound_info3),
    ];
    for (index, (sound_char, info)) in sounds.iter().enumerate() {
        let mut raw = RawAttrs::from([("keyMode".to_string(), KEY_MODE_NORMAL.to_string())]);
        let mut envelope = Vec::new();
        if *sound_char > 0
            && let Some(info) = info
        {
            let (attrs, env) = super::media::sound_usage_attrs(converter, *sound_char, info);
            raw.extend(attrs);
            envelope = env;
        }
        frames.push(XflFrame {
            index,
            duration: 1,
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
    }
    Some(Layer {
        name: Some("Layer 1".to_string()),
        layer_type: LayerType::Normal,
        parent_layer_index: None,
        frames,
        children: Vec::new(),
        raw_attrs: RawAttrs::new(),
    })
}

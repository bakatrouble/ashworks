// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-depth frame collapse into keyframes
//! (Java `convertFrames` duration logic) plus
//! shape/classic/motion tween application.

use ash_xfl::Frame as XflFrame;
use ash_xfl::{RawAttrs, TimelineElement};

use ffdec_swf::timeline::builder::Timeline;

use super::KEY_MODE_NORMAL;
use super::depth::{character_bounds, depth_elements};
use crate::xfl::classic_tween_detector::apply_classic_tweens;
use crate::xfl::converter::character::character_id;
use crate::xfl::converter::character::is_morph_shape;
use crate::xfl::converter::context::Converter;
use crate::xfl::morph_shape_raw::{
    RawMorphSample, apply_raw_morph_tweens, matrix_key, reconcile_morph_spans,
};
use crate::xfl::morph_shape_tween::MorphSample;
use crate::xfl::morph_shape_tween::sample;
use crate::xfl::morph_shape_tween_apply::apply_shape_tweens;
use ffdec_swf::timeline::depth_state::DepthState;
use ffdec_swf::types::clip_actions::ClipActions;
use ffdec_swf::types::color_transform::ColorTransform;
use ffdec_swf::types::matrix::Matrix;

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
    if state.key() {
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

/// Memo key for `depth_elements` reuse across consecutive
/// frames at one depth: exactly the `DepthState` fields
/// `depth_elements` reads (resolved character, matrix,
/// ratio, instance name/class, color transform, cache flag,
/// blend mode, filters, visibility, clip actions). Frames
/// whose state repeats verbatim (the common static-instance
/// case over long spans) skip reconversion and the deep
/// element compare — converted elements are a pure function
/// of this key plus converter lookup state.
#[derive(PartialEq)]
struct FrameKey {
    character_id: i32,
    matrix: Option<Matrix>,
    ratio: i32,
    instance_name: Option<String>,
    class_name: Option<String>,
    color_trans_form: Option<ColorTransform>,
    cache_as_bitmap_flag: bool,
    blend_mode: i32,
    filters_debug: String,
    is_visible: bool,
    clip_actions: Option<ClipActions>,
}

fn frame_key(converter: &Converter<'_>, state: &DepthState) -> FrameKey {
    let character_id = if state.character_id == -1 {
        match &state.class_name {
            Some(class) => converter
                .swf
                .get_character_by_class(class)
                .and_then(character_id)
                .unwrap_or(-1),
            None => -1,
        }
    } else {
        state.character_id
    };
    FrameKey {
        character_id,
        matrix: state.matrix.clone(),
        ratio: state.ratio,
        instance_name: state.instance_name.clone(),
        class_name: state.class_name.clone(),
        color_trans_form: state.color_trans_form.clone(),
        cache_as_bitmap_flag: state.cache_as_bitmap_flag(),
        blend_mode: state.blend_mode,
        filters_debug: format!("{:?}", state.filters),
        is_visible: state.is_visible(),
        clip_actions: state.clip_actions.clone(),
    }
}

/// Collapse per-frame elements into keyframes (Java `convertFrames` duration logic).
pub(super) fn collapse_depth_frames(
    converter: &mut Converter<'_>,
    timeline: &Timeline,
    depth: i32,
    frame_range: std::ops::RangeInclusive<usize>,
) -> Vec<XflFrame> {
    let mut walk = DepthCollapseWalk::new(converter, timeline, depth);
    for offset in frame_range.clone() {
        walk.step(offset, *frame_range.start());
    }
    walk.finish()
}

/// Per-depth collapse walk state.
struct DepthCollapseWalk<'a, 'b> {
    converter: &'b mut Converter<'a>,
    timeline: &'b Timeline,
    depth: i32,
    frames: Vec<XflFrame>,
    instance_starts: std::collections::HashSet<i32>,
    registration_points: std::collections::HashMap<String, (f64, f64)>,
    morph_samples: std::collections::BTreeMap<usize, MorphSample>,
    raw_morph_samples: std::collections::BTreeMap<usize, RawMorphSample>,
    last_tween_instance: Option<i64>,
    last_elements: Vec<TimelineElement>,
    last_key: Option<FrameKey>,
    bounds_cache: std::collections::HashMap<i32, Option<(i32, i32, i32, i32)>>,
    last_index: Option<usize>,
    duration: u32,
}

impl<'a, 'b> DepthCollapseWalk<'a, 'b> {
    /// Creates an empty collapse walk.
    fn new(converter: &'b mut Converter<'a>, timeline: &'b Timeline, depth: i32) -> Self {
        Self {
            converter,
            timeline,
            depth,
            frames: Vec::new(),
            instance_starts: std::collections::HashSet::new(),
            registration_points: std::collections::HashMap::new(),
            morph_samples: std::collections::BTreeMap::new(),
            raw_morph_samples: std::collections::BTreeMap::new(),
            last_tween_instance: None,
            last_elements: Vec::new(),
            last_key: None,
            bounds_cache: std::collections::HashMap::new(),
            last_index: None,
            duration: 0,
        }
    }

    /// Pushes one collapsed keyframe.
    fn push_frame(&mut self, index: usize, duration: u32, elements: Vec<TimelineElement>) {
        self.frames.push(XflFrame {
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
    }

    /// Layer state and elements of one frame (memoized on
    /// an unchanged placement key).
    fn frame_elements(&mut self, offset: usize) -> (Option<FrameKey>, Vec<TimelineElement>) {
        let state_opt = self
            .timeline
            .frames
            .get(offset)
            .and_then(|frame| frame.layer(self.depth));
        let key = state_opt.map(|state| frame_key(self.converter, state));
        // Memoized conversion: an unchanged placement state
        // reuses the previous frame's elements verbatim
        // (conversion is a pure function of the key).
        let elements = if key.is_some() && key == self.last_key {
            self.last_elements.clone()
        } else {
            state_opt.map_or_else(Vec::new, |state| depth_elements(self.converter, state))
        };
        (key, elements)
    }

    /// Morph pose sample for shape-tween detection (Java
    /// `MorphShapeTween.sample` in convertFrames); wrapped
    /// morphs convert as library symbols instead.
    fn record_morph_sample(&mut self, offset: usize, elements: &[TimelineElement]) {
        let Some(state) = self
            .timeline
            .frames
            .get(offset)
            .and_then(|frame| frame.layer(self.depth))
        else {
            return;
        };
        let character_id = state.character_id;
        if character_id <= 0
            || self.converter.morph_symbols.contains(character_id)
            || !self
                .converter
                .swf
                .get_character(character_id)
                .is_some_and(is_morph_shape)
        {
            return;
        }
        let matrix = state.matrix.clone().unwrap_or_default();
        let ratio = state.ratio.clamp(0, 65535);
        self.raw_morph_samples.insert(
            offset,
            RawMorphSample {
                character_id,
                ratio,
                matrix_key: matrix_key(&matrix),
            },
        );
        if let Some(sample) = sample(self.converter, character_id, state.ratio, &matrix, elements) {
            self.morph_samples.insert(offset, sample);
        }
    }

    /// Registration point of a tween instance start (Java
    /// `registrationPoints`, XFLConverter.java:770-775):
    /// (-Xmin/width, -Ymin/height), 0 on a zero extent.
    fn record_registration_point(&mut self, offset: usize) {
        if let Some(state) = self
            .timeline
            .frames
            .get(offset)
            .and_then(|frame| frame.layer(self.depth))
            && state.character_id > 0
        {
            let char_id = state.character_id;
            let name = self.converter.symbol_name(char_id, "Symbol");
            let bounds = *self.bounds_cache.entry(char_id).or_insert_with(|| {
                let mut visited = std::collections::HashSet::new();
                character_bounds(self.converter, char_id, &mut visited)
            });
            if let Some((x_min, y_min, x_max, y_max)) = bounds {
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
                self.registration_points.entry(name).or_insert(point);
            }
        }
    }

    /// Instance-start tracking: tween instance starts follow
    /// Java `newInstance` (instanceId change), not every key
    /// placement: a move placement keeps the same instance.
    fn record_instance_start(&mut self, offset: usize) {
        let current_instance = self
            .timeline
            .frames
            .get(offset)
            .and_then(|frame| frame.layer(self.depth))
            .map(|state| state.instance_id);
        if current_instance.is_some() && current_instance != self.last_tween_instance {
            self.instance_starts
                .insert(i32::try_from(offset).unwrap_or(i32::MAX));
            self.last_tween_instance = current_instance;
            self.record_registration_point(offset);
        }
    }

    /// Advances the keyframe duration or pushes the
    /// previous keyframe.
    fn advance_keyframe(
        &mut self,
        offset: usize,
        start: bool,
        key: Option<&FrameKey>,
        elements: &[TimelineElement],
    ) {
        if let Some(prev_index) = self.last_index {
            if start || key != self.last_key.as_ref() || elements != self.last_elements.as_slice() {
                let duration = self.duration;
                let taken = std::mem::take(&mut self.last_elements);
                self.push_frame(prev_index, duration, taken);
                self.last_index = Some(offset);
                self.duration = 1;
            } else {
                self.duration += 1;
            }
        } else {
            self.last_index = Some(offset);
            self.duration = 1;
        }
    }

    /// One frame-range offset step.
    fn step(&mut self, offset: usize, range_start: usize) {
        let (key, elements) = self.frame_elements(offset);
        self.record_morph_sample(offset, &elements);
        let start = is_instance_start(self.timeline, offset - range_start, self.depth);
        self.record_instance_start(offset);
        self.advance_keyframe(offset, start, key.as_ref(), &elements);
        self.last_elements = elements;
        self.last_key = key;
    }

    /// Flushes the last keyframe and applies tweens.
    fn finish(self) -> Vec<XflFrame> {
        let mut frames = self.frames;
        if let Some(prev_index) = self.last_index {
            // Inline push (frames moved out of the walk).
            frames.push(pending_frame(prev_index, self.duration, self.last_elements));
        }
        // Shape-tween recovery runs before classic/motion
        // detection on the same frames (Java order,
        // XFLConverter.java:3283-3288).
        // Reconciled morph spans: sampled when every frame sampled,
        // raw fallback otherwise.
        let mut samples = self.morph_samples;
        let raw_morphs =
            reconcile_morph_spans(self.raw_morph_samples, &mut samples, &self.instance_starts);
        let frames = apply_shape_tweens(frames, &samples, &self.instance_starts);
        // Raw fallback for morphs outside the single-contour sampler.
        let frames = apply_raw_morph_tweens(frames, &raw_morphs, &self.instance_starts);
        // Classic/motion recovery over the collapsed samples.
        apply_classic_tweens(
            frames,
            &self.instance_starts,
            self.converter.settings.tween_detection_quality,
            f64::from(self.converter.swf.frame_rate),
            &self.registration_points,
        )
    }
}

/// One collapsed keyframe (see `DepthCollapseWalk::push_frame`).
fn pending_frame(index: usize, duration: u32, elements: Vec<TimelineElement>) -> XflFrame {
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
        elements,
        raw_attrs: RawAttrs::from([("keyMode".to_string(), KEY_MODE_NORMAL.to_string())]),
    }
}

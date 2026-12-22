// SPDX-License-Identifier: LGPL-3.0-or-later
//! Motion property builders (Java
//! `MotionTweenDetector.writeProperty` /
//! `writeChannel` / `writeSampledProperty` /
//! `sampledValue` / `sampledTransform` and
//! `FilterTweenDetector.write` /
//! `writeAlphaMotion`, model form).

use ash_xfl::{MotionKeyframe, MotionObject, MotionProperty, MotionSettings, RawAttrs, TimeMap};

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_filter_write::filter_properties;
use crate::flash::xfl::motion_tween_segments::Segment;
use crate::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};

const MATRIX_TOLERANCE: f64 = 2.0 / 65536.0;

fn base_attrs() -> RawAttrs {
    RawAttrs::from([
        ("readonly".to_string(), "0".to_string()),
        ("visible".to_string(), "1".to_string()),
    ])
}

fn keyframe(time: f64, anchor: f64, previous: (f64, f64), next: (f64, f64)) -> MotionKeyframe {
    MotionKeyframe {
        time,
        anchor,
        previous,
        next,
        color_value: None,
        gradient_colors: None,
        gradient_indexes: None,
    }
}

/// Constant curve `[v; 4]`.
#[must_use]
pub const fn constant_curve(value: f64) -> [f64; 4] {
    [value, value, value, value]
}

#[expect(
    clippy::float_cmp,
    reason = "constant() exact curve equality by design"
)]
fn is_constant(curve: &[f64; 4]) -> bool {
    curve[0] == curve[1] && curve[0] == curve[2] && curve[0] == curve[3]
}

/// Single-curve property (Java `writeProperty`).
#[must_use]
#[expect(clippy::float_cmp, reason = "writeProperty constant-curve check")]
pub fn write_property(
    id: &str,
    curve: [f64; 4],
    last_time: f64,
    time_map_index: usize,
) -> MotionProperty {
    let handle_time = if is_constant(&curve) {
        0.0
    } else {
        last_time / 3.0
    };
    let mut keyframes = vec![keyframe(
        0.0,
        curve[0],
        (0.0, curve[0]),
        (handle_time, curve[1]),
    )];
    if curve[0] != curve[1] || curve[0] != curve[2] || curve[0] != curve[3] {
        keyframes.push(keyframe(
            last_time,
            curve[3],
            (-handle_time, curve[2]),
            (0.0, curve[3]),
        ));
    }
    MotionProperty {
        id: id.to_string(),
        enabled: true,
        ignore_time_map: Some(time_map_index == 0),
        time_map_index: (time_map_index != 0).then_some(time_map_index),
        keyframes,
        raw_attrs: base_attrs(),
    }
}

/// Curve or segmented property (Java
/// `writeChannel`).
#[must_use]
pub fn write_channel_property(
    id: &str,
    curve: [f64; 4],
    last_time: f64,
    time_map_index: usize,
    segments: Option<&[Segment]>,
    scale: f64,
) -> MotionProperty {
    let Some(segments) = segments else {
        return write_property(id, curve, last_time, time_map_index);
    };
    let mut keyframes = Vec::with_capacity(segments.len() + 1);
    for key in 0..=segments.len() {
        let previous = (key > 0).then(|| segments[key - 1]);
        let next = segments.get(key).copied();
        let t = match (next, previous) {
            (Some(s), _) => s.start,
            (None, Some(s)) => s.end,
            (None, None) => 0.0,
        };
        let anchor = match (next, previous) {
            (Some(s), _) => s.curve[0] * scale,
            (None, Some(s)) => s.curve[3] * scale,
            (None, None) => 0.0,
        };
        let prev_time = previous.map_or(0.0, |s| -(s.end - s.start) * last_time / 3.0);
        let next_time = next.map_or(0.0, |s| (s.end - s.start) * last_time / 3.0);
        let prev_value = previous.map_or(anchor, |s| s.curve[2] * scale);
        let next_value = next.map_or(anchor, |s| s.curve[1] * scale);
        keyframes.push(keyframe(
            (t * last_time).round(),
            anchor,
            (prev_time, prev_value),
            (next_time, next_value),
        ));
    }
    MotionProperty {
        id: id.to_string(),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes,
        raw_attrs: base_attrs(),
    }
}

fn sampled_value(sample: &Sample, first: &Sample, component: usize) -> f64 {
    if component < 2 {
        return sample.values[component] - first.values[component];
    }
    if component < 6 {
        // Fit validated sampled_transform for every sample.
        return sampled_transform(sample).map_or(0.0, |v| v[component - 2]);
    }
    if component < 10 {
        // Native publishes quantize even interior property keys to whole
        // percentages; pick the closest representable fixed8 value.
        let percent = sample.values[component] * 100.0;
        let lower = percent.floor();
        let upper = percent.ceil();
        let expected = (sample.values[component] * 256.0).round();
        let lower_error = ((lower * 256.0 / 100.0).round() - expected).abs();
        let upper_error = ((upper * 256.0 / 100.0).round() - expected).abs();
        return (if lower_error <= upper_error {
            lower
        } else {
            upper
        }) + 0.001;
    }
    sample.values[component]
}

/// Per-frame sampled property (Java
/// `writeSampledProperty`): keys at every held
/// SWF frame so Adobe cannot interpolate
/// through constant intervals.
#[must_use]
#[expect(clippy::float_cmp, reason = "sampled-property change detection")]
pub fn write_sampled_property(
    id: &str,
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
) -> MotionProperty {
    let first = &samples[start];
    let begin = sampled_value(first, first, component);
    let mut changing = false;
    for sample in &samples[start + 1..=end] {
        changing |= sampled_value(sample, first, component) != begin;
    }
    let mut keyframes = Vec::new();
    let last_f = if changing { end } else { start };
    for (offset, sample) in samples[start..=last_f].iter().enumerate() {
        let f = start + offset;
        let last_frame = if f == end || !changing {
            sample.index
        } else {
            sample.index + sample.duration - 1
        };
        for frame in sample.index..=last_frame {
            let value = sampled_value(sample, first, component);
            let time = f64::from(frame - first.index) * 1000.0;
            keyframes.push(keyframe(time, value, (0.0, value), (0.0, value)));
        }
    }
    MotionProperty {
        id: id.to_string(),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes,
        raw_attrs: base_attrs(),
    }
}

/// CS6 snapped transform decomposition
/// `[scaleX*100, scaleY*100, degX, degY]`, or
/// `None` when the rounded lookup cannot
/// reproduce the matrix (Java
/// `sampledTransform`).
#[must_use]
pub fn sampled_transform(sample: &Sample) -> Option<[f64; 4]> {
    let mut result = [0.0; 4];
    for axis in 0..2 {
        let mut scale = sample.values[2 + axis];
        let degrees = (sample.values[4 + axis].to_degrees() * 4.0).round() / 4.0;
        let angle = degrees.to_radians();
        let (first_c, second_c) = if axis == 0 {
            (angle.cos(), angle.sin())
        } else {
            (-angle.sin(), angle.cos())
        };
        let snapped = (scale * 100.0).round() / 100.0;
        let offset = axis * 2;
        if (snapped - scale).abs() < 0.00001
            && (snapped * first_c - sample.matrix[offset]).abs() <= MATRIX_TOLERANCE
            && (snapped * second_c - sample.matrix[offset + 1]).abs() <= MATRIX_TOLERANCE
        {
            scale = snapped;
        }
        if (scale * first_c - sample.matrix[offset]).abs() > MATRIX_TOLERANCE
            || (scale * second_c - sample.matrix[offset + 1]).abs() > MATRIX_TOLERANCE
        {
            return None;
        }
        result[axis] = scale * 100.0;
        result[2 + axis] = degrees;
    }
    Some(result)
}

/// Arguments for [`alpha_motion_object`].
pub struct AlphaMotionObjectArgs<'a1> {
    pub samples: &'a1 [Sample],
    pub start: usize,
    pub end: usize,
    pub frame_rate: f64,
    pub registration_point: (f64, f64),
    pub alpha_begin: f64,
    pub alpha_finish: f64,
    pub alpha_strength: i32,
}

/// Alpha-only motion object (Java
/// `writeAlphaMotion`).
#[must_use]
pub fn alpha_motion_object(args: &AlphaMotionObjectArgs<'_>) -> MotionObject {
    let AlphaMotionObjectArgs {
        samples,
        start,
        end,
        frame_rate,
        registration_point,
        alpha_begin,
        alpha_finish,
        alpha_strength,
    } = *args;
    let initial = &samples[start].values;
    let last_time = f64::from(samples[end].index - samples[start].index) * 1000.0;
    let rotation = initial[4].to_degrees();
    let skew = (initial[5] - initial[4]).to_degrees();
    let mut properties = vec![
        write_property("Motion_X", constant_curve(0.0), last_time, 0),
        write_property("Motion_Y", constant_curve(0.0), last_time, 0),
        write_property("Rotation_Z", constant_curve(rotation), last_time, 0),
        write_property("Skew_X", constant_curve(skew), last_time, 0),
        write_property("Skew_Y", constant_curve(0.0), last_time, 0),
        write_property("Scale_X", constant_curve(initial[2] * 100.0), last_time, 0),
        write_property("Scale_Y", constant_curve(initial[3] * 100.0), last_time, 0),
    ];
    properties.push(MotionProperty {
        id: "Alpha_Amount".to_string(),
        enabled: true,
        ignore_time_map: Some(false),
        time_map_index: Some(1),
        keyframes: vec![
            keyframe(0.0, alpha_begin, (0.0, alpha_begin), (0.0, alpha_begin)),
            keyframe(
                last_time,
                alpha_finish,
                (0.0, alpha_finish),
                (0.0, alpha_finish),
            ),
        ],
        raw_attrs: base_attrs(),
    });
    properties.extend(filter_properties(samples, start, end));
    let _ = NativeTimeMap::new(TimeMapType::DualQuadratic, alpha_strength);
    MotionObject {
        time_scale: (frame_rate * 1000.0).round(),
        duration: last_time + 1000.0,
        time_maps: vec![
            TimeMap {
                strength: 0,
                type_name: "Quadratic".to_string(),
                intervals: 0,
            },
            TimeMap {
                strength: alpha_strength,
                type_name: "DualQuadratic".to_string(),
                intervals: 0,
            },
        ],
        settings: MotionSettings {
            orient_to_path: 0.0,
            xform_pt_x_offset_pct: registration_point.0,
            xform_pt_y_offset_pct: registration_point.1,
            xform_pt_z_offset_px: 0.0,
        },
        properties,
    }
}

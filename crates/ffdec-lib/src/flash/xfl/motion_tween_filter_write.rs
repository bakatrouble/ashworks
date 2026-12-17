// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter motion properties (Java
//! `FilterTweenDetector.write` / `writeKeys` /
//! `writeGradient`, lines 333-430, model form).

use flex_xfl::{MotionKeyframe, MotionProperty, RawAttrs};

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::filter_tween_detector::strength_percent;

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

fn packed_color(values: &[f64], component: usize) -> u32 {
    let mut packed: u32 = 0;
    for c in 0..4 {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Java (long) channel packing of validated bytes"
        )]
        let channel = values[component + c] as u32;
        packed = (packed << 8) | channel;
    }
    packed
}

#[allow(
    clippy::needless_range_loop,
    clippy::float_cmp,
    reason = "mirrors the Java writeKeys change detection"
)]
fn expanded_frames(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    span: usize,
) -> Vec<(f64, usize, i32)> {
    // (value-at-frame, sample idx, frame index) per emitted keyframe frame.
    let first = &samples[start];
    let mut changing = false;
    for f in start + 1..=end {
        for c in 0..span {
            changing |= samples[f].values[component + c] != first.values[component + c];
        }
    }
    let mut out = Vec::new();
    let last_f = if changing { end } else { start };
    for f in start..=last_f {
        let sample = &samples[f];
        let last_frame = if f == end || !changing {
            sample.index
        } else {
            sample.index + sample.duration - 1
        };
        for frame in sample.index..=last_frame {
            out.push((0.0, f, frame));
        }
    }
    out
}

/// Filter motion properties (Java
/// `FilterTweenDetector.write`, model form).
#[must_use]
pub fn filter_properties(samples: &[Sample], start: usize, end: usize) -> Vec<MotionProperty> {
    let mut properties = Vec::new();
    for filter in &samples[start].filters {
        let property_prefix = if filter.prefix == "AdjustColor" {
            "AdjColor"
        } else {
            filter.prefix
        };
        for (p, attribute) in filter.numeric.iter().enumerate() {
            let name = match attribute.chars().next() {
                Some(ch) => ch.to_uppercase().collect::<String>() + &attribute[1..],
                None => (*attribute).to_string(),
            };
            let id = format!("{property_prefix}_{name}");
            properties.push(filter_key_property(
                &id,
                samples,
                start,
                end,
                filter.offset + p,
                1,
                false,
            ));
        }
        for (setting_name, setting_value) in &filter.settings {
            let mut attrs = base_attrs();
            attrs.insert("value".to_string(), setting_value.clone());
            properties.push(MotionProperty {
                id: format!("{}_{}", filter.prefix, setting_name),
                enabled: true,
                ignore_time_map: None,
                time_map_index: None,
                keyframes: Vec::new(),
                raw_attrs: attrs,
            });
        }
        for (p, color_name) in filter.colors.iter().enumerate() {
            let name = if *color_name == "highlightColor" {
                "HilightColor".to_string()
            } else {
                match color_name.chars().next() {
                    Some(ch) => ch.to_uppercase().collect::<String>() + &color_name[1..],
                    None => (*color_name).to_string(),
                }
            };
            let prop_id = format!("{}_{name}", filter.prefix);
            properties.push(filter_key_property(
                &prop_id,
                samples,
                start,
                end,
                filter.offset + filter.numeric.len() + 4 * p,
                4,
                true,
            ));
        }
        if filter.gradient_stops > 0 {
            properties.push(gradient_property(filter, samples, start, end));
        }
    }
    properties
}

fn filter_key_property(
    id: &str,
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    span: usize,
    color: bool,
) -> MotionProperty {
    let first_index = samples[start].index;
    let frames = expanded_frames(samples, start, end, component, span);
    let mut keyframes = Vec::with_capacity(frames.len());
    for (_, f, frame) in frames {
        let sample = &samples[f];
        let time = f64::from(frame - first_index) * 1000.0;
        if color {
            keyframes.push(MotionKeyframe {
                time,
                anchor: 0.0,
                previous: (0.0, 0.0),
                next: (0.0, 0.0),
                color_value: Some(packed_color(&sample.values, component)),
                gradient_colors: None,
                gradient_indexes: None,
            });
        } else {
            #[allow(
                clippy::cast_precision_loss,
                reason = "integer percent -100..=100 exactly representable"
            )]
            let numeric = if id.ends_with("_Strength") {
                strength_percent(sample.values[component]) as f64
            } else {
                sample.values[component]
            };
            keyframes.push(keyframe(time, numeric, (0.0, numeric), (0.0, numeric)));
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

fn gradient_property(
    filter: &crate::flash::xfl::filter_tween_detector::FilterChannel,
    samples: &[Sample],
    start: usize,
    end: usize,
) -> MotionProperty {
    let base = filter.offset + filter.numeric.len();
    let first_index = samples[start].index;
    let frames = expanded_frames(samples, start, end, base, 5 * filter.gradient_stops);
    let mut keyframes = Vec::with_capacity(frames.len());
    for (_, f, frame) in frames {
        let sample = &samples[f];
        let mut colors: Vec<u32> = Vec::with_capacity(filter.gradient_stops);
        let mut indexes: Vec<u8> = Vec::with_capacity(filter.gradient_stops);
        for stop in 0..filter.gradient_stops {
            colors.push(packed_color(&sample.values, base + 5 * stop));
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_precision_loss,
                clippy::cast_sign_loss,
                reason = "ratio byte 0..=255 integral channel value"
            )]
            let index = sample.values[base + 5 * stop + 4] as u8;
            indexes.push(index);
        }
        keyframes.push(MotionKeyframe {
            time: f64::from(frame - first_index) * 1000.0,
            anchor: 0.0,
            previous: (0.0, 0.0),
            next: (0.0, 0.0),
            color_value: None,
            gradient_colors: Some(colors),
            gradient_indexes: Some(indexes),
        });
    }
    MotionProperty {
        id: format!("{}_Gradient", filter.prefix),
        enabled: true,
        ignore_time_map: Some(true),
        time_map_index: None,
        keyframes,
        raw_attrs: base_attrs(),
    }
}

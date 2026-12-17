// SPDX-License-Identifier: LGPL-3.0-or-later
//! Motion span verification and AnimationCore
//! model assembly (Java `MotionTweenDetector.fit`
//! verification loop lines 332-380 and writer
//! orchestration lines 381-494, model form).

use flex_xfl::{MotionObject, MotionProperty, MotionSettings, TimeMap};

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_filter_write::filter_properties;
use crate::flash::xfl::motion_tween_fit::{
    MATRIX_TOLERANCE, evaluate_channel, matches_position, tolerance,
};
use crate::flash::xfl::motion_tween_segments::Segment;
use crate::flash::xfl::motion_tween_write::{
    write_channel_property, write_property, write_sampled_property,
};
use crate::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};

const COLOR_PROPERTIES: [&str; 8] = [
    "AdvClr_R_Pct",
    "AdvClr_G_Pct",
    "AdvClr_B_Pct",
    "AdvClr_A_Pct",
    "AdvClr_R_Offset",
    "AdvClr_G_Offset",
    "AdvClr_B_Offset",
    "AdvClr_A_Offset",
];

#[allow(clippy::float_cmp, reason = "Java constant() exact curve equality")]
pub(crate) fn is_constant(curve: &[f64; 4]) -> bool {
    curve[0] == curve[1] && curve[0] == curve[2] && curve[0] == curve[3]
}

#[allow(clippy::float_cmp, reason = "Java linear() tolerance comparison")]
pub(crate) fn is_linear(curve: &[f64; 4]) -> bool {
    let delta = curve[3] - curve[0];
    (curve[1] - curve[0] - delta / 3.0).abs() <= 0.051
        && (curve[2] - curve[0] - 2.0 * delta / 3.0).abs() <= 0.051
}
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

#[allow(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "mirrors the Java verification loop over all channels"
)]
pub(crate) fn verify_channels(
    samples: &[Sample],
    start: usize,
    end: usize,
    curves: &[[f64; 4]],
    maps: &[Option<NativeTimeMap>],
    pieces: &[Option<Vec<Segment>>],
    sampled_colors: &mut [bool; 4],
    budget: &mut TweenDetectionBudget,
) -> Result<bool, BudgetExhausted> {
    let first_frame = samples[start].index;
    let frame_count = samples[end].index - first_frame;
    let width = curves.len();
    // Verify actual matrices and color curves.
    for f in start..=end {
        budget.consume(1)?;
        let sample = &samples[f];
        let last_frame = if f == end {
            sample.index
        } else {
            sample.index + sample.duration - 1
        };
        for frame in sample.index..=last_frame {
            let t = f64::from(frame - first_frame) / f64::from(frame_count);
            for property in 6..width {
                let component = property;
                let predicted = evaluate_channel(
                    &curves[property],
                    maps[property].as_ref(),
                    pieces[property].as_deref(),
                    t,
                );
                if (sample.values[component] - predicted).abs() > tolerance(component, sample) {
                    return Ok(false);
                }
                let changing = pieces[property].is_some() || !is_constant(&curves[property]);
                if component < 10 && changing && frame != first_frame && frame != samples[end].index
                {
                    let percent = (predicted * 100.0).floor().clamp(0.0, 100.0);
                    let published = (percent * 256.0 / 100.0).round() / 256.0;
                    if (sample.values[component] - published).abs() > 1.0 / 256.0 {
                        sampled_colors[property - 6] = true;
                    }
                }
            }
            if !matches_position(
                sample.values[0],
                evaluate_channel(&curves[0], maps[0].as_ref(), pieces[0].as_deref(), t),
                maps[0].as_ref(),
            ) || !matches_position(
                sample.values[1],
                evaluate_channel(&curves[1], maps[1].as_ref(), pieces[1].as_deref(), t),
                maps[1].as_ref(),
            ) {
                return Ok(false);
            }
            let sx = evaluate_channel(&curves[2], maps[2].as_ref(), pieces[2].as_deref(), t);
            let sy = evaluate_channel(&curves[3], maps[3].as_ref(), pieces[3].as_deref(), t);
            let rotation = evaluate_channel(&curves[4], maps[4].as_ref(), pieces[4].as_deref(), t);
            let y_rotation =
                rotation + evaluate_channel(&curves[5], maps[5].as_ref(), pieces[5].as_deref(), t);
            if sx <= 0.0 || sy == 0.0 {
                return Ok(false);
            }
            let matrix = [
                sx * rotation.cos(),
                sx * rotation.sin(),
                -sy * y_rotation.sin(),
                sy * y_rotation.cos(),
            ];
            for i in 0..4 {
                if (sample.matrix[i] - matrix[i]).abs() > MATRIX_TOLERANCE {
                    return Ok(false);
                }
            }
        }
    }

    Ok(true)
}

#[allow(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    clippy::cognitive_complexity,
    reason = "mirrors the Java AnimationCore writer orchestration"
)]
pub(crate) fn build_motion_object(
    samples: &[Sample],
    start: usize,
    end: usize,
    frame_rate: f64,
    registration_point: (f64, f64),
    curves: &mut [[f64; 4]],
    maps: &[Option<NativeTimeMap>],
    pieces: &mut [Option<Vec<Segment>>],
    sampled_colors: [bool; 4],
    sampled_position: bool,
    sampled_transform_flag: bool,
) -> MotionObject {
    let first = samples[start].values.clone();
    let width = curves.len();

    // Motion XML stores relative displacement,
    // absolute scale percentages, degrees.
    for i in 0..4 {
        curves[0][i] -= first[0];
        curves[1][i] -= first[1];
        curves[2][i] *= 100.0;
        curves[3][i] *= 100.0;
        curves[5][i] = curves[5][i].to_degrees();
        curves[4][i] = curves[4][i].to_degrees();
    }
    for property in 0..6 {
        if let Some(segments) = &mut pieces[property] {
            for segment in segments.iter_mut() {
                for value in &mut segment.curve {
                    if property < 2 {
                        *value -= first[property];
                    } else if property < 4 {
                        *value *= 100.0;
                    } else {
                        *value = value.to_degrees();
                    }
                }
            }
        }
    }
    let last_time = f64::from(samples[end].index - samples[start].index) * 1000.0;
    // TimeMap indices (Java lines 413-430).
    let mut time_maps: Vec<NativeTimeMap> = vec![NativeTimeMap::new(TimeMapType::Quadratic, 0)];
    let mut map_indices = vec![0_usize; width];
    for property in 0..width.min(14) {
        let Some(map) = maps[property] else { continue };
        if (property < 2 && sampled_position)
            || ((2..6).contains(&property) && sampled_transform_flag)
            || ((6..10).contains(&property) && sampled_colors[property - 6])
        {
            continue;
        }
        if let Some(index) = time_maps.iter().position(|m| *m == map) {
            map_indices[property] = index;
        } else {
            map_indices[property] = time_maps.len();
            time_maps.push(map);
        }
    }
    let mut properties: Vec<MotionProperty> = Vec::new();
    if sampled_position {
        properties.push(write_sampled_property("Motion_X", samples, start, end, 0));
        properties.push(write_sampled_property("Motion_Y", samples, start, end, 1));
    } else {
        properties.push(write_channel_property(
            "Motion_X",
            curves[0],
            last_time,
            map_indices[0],
            pieces[0].as_deref(),
            1.0,
        ));
        properties.push(write_channel_property(
            "Motion_Y",
            curves[1],
            last_time,
            map_indices[1],
            pieces[1].as_deref(),
            1.0,
        ));
    }
    if sampled_transform_flag {
        properties.push(write_property("Rotation_Z", [0.0; 4], last_time, 0));
    } else {
        properties.push(write_channel_property(
            "Rotation_Z",
            curves[4],
            last_time,
            map_indices[4],
            pieces[4].as_deref(),
            1.0,
        ));
    }
    if sampled_transform_flag {
        properties.push(write_sampled_property("Skew_X", samples, start, end, 5));
        properties.push(write_sampled_property("Scale_X", samples, start, end, 2));
        properties.push(write_sampled_property("Scale_Y", samples, start, end, 3));
    } else {
        properties.push(write_channel_property(
            "Skew_X",
            curves[5],
            last_time,
            map_indices[5],
            pieces[5].as_deref(),
            1.0,
        ));
        properties.push(write_channel_property(
            "Scale_X",
            curves[2],
            last_time,
            map_indices[2],
            pieces[2].as_deref(),
            1.0,
        ));
        properties.push(write_channel_property(
            "Scale_Y",
            curves[3],
            last_time,
            map_indices[3],
            pieces[3].as_deref(),
            1.0,
        ));
    }
    if sampled_transform_flag {
        properties.push(write_sampled_property("Skew_Y", samples, start, end, 4));
    } else {
        properties.push(write_property("Skew_Y", [0.0; 4], last_time, 0));
    }
    for (property, name) in COLOR_PROPERTIES.iter().enumerate() {
        let mut curve = curves[property + 6];
        if property < 4 {
            for value in &mut curve {
                *value *= 100.0;
            }
        }
        if property < 4 && sampled_colors[property] {
            properties.push(write_sampled_property(
                name,
                samples,
                start,
                end,
                property + 6,
            ));
        } else {
            properties.push(write_channel_property(
                name,
                curve,
                last_time,
                map_indices[property + 6],
                pieces[property + 6].as_deref(),
                if property < 4 { 100.0 } else { 1.0 },
            ));
        }
    }
    properties.extend(filter_properties(samples, start, end));
    MotionObject {
        time_scale: (frame_rate * 1000.0).round(),
        duration: last_time + 1000.0,
        time_maps: time_maps
            .iter()
            .map(|map| TimeMap {
                strength: map.strength,
                type_name: map.type_.xml_name().to_string(),
                intervals: map.intervals(),
            })
            .collect(),
        settings: MotionSettings {
            orient_to_path: 0.0,
            xform_pt_x_offset_pct: registration_point.0,
            xform_pt_y_offset_pct: registration_point.1,
            xform_pt_z_offset_px: 0.0,
        },
        properties,
    }
}

/// Whether every strength channel has a native
/// integer percent (Java `nativeStrengths`).
#[must_use]
#[allow(
    clippy::needless_range_loop,
    reason = "frame-position arithmetic mirrors the Java loops"
)]
pub(crate) fn native_strengths(samples: &[Sample], start: usize, end: usize) -> bool {
    for f in start..=end {
        let sample = &samples[f];
        for filter in &sample.filters {
            for (pos, name) in filter.numeric.iter().enumerate() {
                if *name == "strength"
                    && crate::flash::xfl::filter_tween_detector::strength_percent(
                        sample.values[filter.offset + pos],
                    ) < 0
                {
                    return false;
                }
            }
        }
    }
    true
}

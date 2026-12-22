// SPDX-License-Identifier: LGPL-3.0-or-later
//! Motion property writers of `build_motion_object`
//! (split of `motion_tween_build` for the layout
//! limit).

use ash_xfl::MotionProperty;

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_build::COLOR_PROPERTIES;
use crate::flash::xfl::motion_tween_segments::Segment;
use crate::flash::xfl::motion_tween_write::{
    write_channel_property, write_property, write_sampled_property,
};
use crate::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};

/// Normalizes curves/pieces into motion XML units.
pub(crate) fn normalize_curves(
    curves: &mut [[f64; 4]],
    pieces: &mut [Option<Vec<Segment>>],
    first: &[f64],
) {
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
}

/// TimeMap table + per-property indices.
pub(crate) fn build_time_maps(
    maps: &[Option<NativeTimeMap>],
    width: usize,
    sampled_position: bool,
    sampled_transform_flag: bool,
    sampled_colors: [bool; 4],
) -> (Vec<NativeTimeMap>, Vec<usize>) {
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
    (time_maps, map_indices)
}

/// Shared inputs of the motion property writers.
pub(crate) struct MotionProps<'a> {
    pub(crate) samples: &'a [Sample],
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) curves: &'a [[f64; 4]],
    pub(crate) pieces: &'a [Option<Vec<Segment>>],
    pub(crate) map_indices: &'a [usize],
    pub(crate) last_time: f64,
    pub(crate) sampled_position: bool,
    pub(crate) sampled_transform_flag: bool,
    pub(crate) sampled_colors: [bool; 4],
}

impl MotionProps<'_> {
    /// Position properties (Motion_X/Y).
    pub(crate) fn position_properties(&self, properties: &mut Vec<MotionProperty>) {
        if self.sampled_position {
            properties.push(write_sampled_property(
                "Motion_X",
                self.samples,
                self.start,
                self.end,
                0,
            ));
            properties.push(write_sampled_property(
                "Motion_Y",
                self.samples,
                self.start,
                self.end,
                1,
            ));
        } else {
            properties.push(write_channel_property(
                "Motion_X",
                self.curves[0],
                self.last_time,
                self.map_indices[0],
                self.pieces[0].as_deref(),
                1.0,
            ));
            properties.push(write_channel_property(
                "Motion_Y",
                self.curves[1],
                self.last_time,
                self.map_indices[1],
                self.pieces[1].as_deref(),
                1.0,
            ));
        }
    }

    /// Rotation/skew/scale properties.
    pub(crate) fn transform_properties(&self, properties: &mut Vec<MotionProperty>) {
        if self.sampled_transform_flag {
            properties.push(write_property("Rotation_Z", [0.0; 4], self.last_time, 0));
        } else {
            properties.push(write_channel_property(
                "Rotation_Z",
                self.curves[4],
                self.last_time,
                self.map_indices[4],
                self.pieces[4].as_deref(),
                1.0,
            ));
        }
        if self.sampled_transform_flag {
            properties.push(write_sampled_property(
                "Skew_X",
                self.samples,
                self.start,
                self.end,
                5,
            ));
            properties.push(write_sampled_property(
                "Scale_X",
                self.samples,
                self.start,
                self.end,
                2,
            ));
            properties.push(write_sampled_property(
                "Scale_Y",
                self.samples,
                self.start,
                self.end,
                3,
            ));
        } else {
            properties.push(write_channel_property(
                "Skew_X",
                self.curves[5],
                self.last_time,
                self.map_indices[5],
                self.pieces[5].as_deref(),
                1.0,
            ));
            properties.push(write_channel_property(
                "Scale_X",
                self.curves[2],
                self.last_time,
                self.map_indices[2],
                self.pieces[2].as_deref(),
                1.0,
            ));
            properties.push(write_channel_property(
                "Scale_Y",
                self.curves[3],
                self.last_time,
                self.map_indices[3],
                self.pieces[3].as_deref(),
                1.0,
            ));
        }
        if self.sampled_transform_flag {
            properties.push(write_sampled_property(
                "Skew_Y",
                self.samples,
                self.start,
                self.end,
                4,
            ));
        } else {
            properties.push(write_property("Skew_Y", [0.0; 4], self.last_time, 0));
        }
    }

    /// Color properties.
    pub(crate) fn color_properties(&self, properties: &mut Vec<MotionProperty>) {
        for (property, name) in COLOR_PROPERTIES.iter().enumerate() {
            let mut curve = self.curves[property + 6];
            if property < 4 {
                for value in &mut curve {
                    *value *= 100.0;
                }
            }
            if property < 4 && self.sampled_colors[property] {
                properties.push(write_sampled_property(
                    name,
                    self.samples,
                    self.start,
                    self.end,
                    property + 6,
                ));
            } else {
                properties.push(write_channel_property(
                    name,
                    curve,
                    self.last_time,
                    self.map_indices[property + 6],
                    self.pieces[property + 6].as_deref(),
                    if property < 4 { 100.0 } else { 1.0 },
                ));
            }
        }
    }
}

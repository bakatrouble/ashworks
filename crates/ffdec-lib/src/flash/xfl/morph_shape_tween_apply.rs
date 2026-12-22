// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shape-tween detection and application
//! (Java `MorphShapeTween.detect` /
//! `detectRanges` / `findTween` / `fit`,
//! lines 330-547), model form over collapsed
//! frames plus per-frame morph samples.

use std::collections::{BTreeMap, HashSet};

use ash_xfl::{Frame as XflFrame, MorphHint, RawAttrs};

use super::classic_tween_detector::TweenRange;
use super::morph_shape_tween::{Curve, MorphSample, sample_element};
use crate::flash::xfl::converter::timeline::KEY_MODE_SHAPE_TWEEN;

struct Match {
    end_pos: usize,
    acceleration: i32,
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "Java (int) Math.round cast on blended deltas"
)]
fn blend(start: i32, end: i32, progress: f64) -> i32 {
    start + ((f64::from(end - start) * progress).round() as i32)
}

fn matches(predicted: i32, actual: i32) -> bool {
    // SWF edge deltas and CS6 integer
    // acceleration are quantized; bound the
    // error to a quarter authoring pixel.
    (i64::from(predicted) - i64::from(actual)).abs() <= 5
}

/// Easing fit over ratio progression (Java
/// `fit`, lines 474-536). Returns XFL
/// acceleration (opposite sign to SWF ease).
#[must_use]
#[expect(
    clippy::many_single_char_names,
    reason = "mirrors the Java fit local names (a/b/c curves, x/y points)"
)]
pub fn fit(
    samples: &BTreeMap<usize, MorphSample>,
    first_index: usize,
    last_index: usize,
) -> Option<i32> {
    let first = samples.get(&first_index)?;
    let last = samples.get(&last_index)?;
    let delta = f64::from(last.ratio - first.ratio);
    if delta == 0.0 {
        return None;
    }
    let mut numerator = 0.0_f64;
    let mut denominator = 0.0_f64;
    for frame in first_index + 1..last_index {
        let sample = samples.get(&frame)?;
        if sample.character_id != first.character_id
            || sample.tx != first.tx
            || sample.ty != first.ty
            || sample.curves.len() != first.curves.len()
        {
            return None;
        }
        #[expect(clippy::cast_precision_loss, reason = "frame positions as f64")]
        let t = (frame - first_index) as f64 / (last_index - first_index) as f64;
        let q = t * (1.0 - t);
        numerator += q * (f64::from(sample.ratio - first.ratio) / delta - t);
        denominator += q * q;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "ease checked against [-100, 100] next"
    )]
    let ease = (100.0 * numerator / denominator).round() as i32;
    if !(-100..=100).contains(&ease) {
        return None;
    }
    for frame in first_index + 1..last_index {
        #[expect(clippy::cast_precision_loss, reason = "frame positions as f64")]
        let t = (frame - first_index) as f64 / (last_index - first_index) as f64;
        let mut progress = t + f64::from(ease) / 100.0 * t * (1.0 - t);
        let sample = &samples[&frame];
        if first.styles_key != last.styles_key
            && (f64::from(first.ratio) + delta * progress - f64::from(sample.ratio)).abs() > 2.0
        {
            return None;
        }
        // Predict the compiled tween's rounding
        // per edge delta (Java line 508).
        progress = (progress * 65535.0).round() / 65535.0;
        let mut x = blend(first.curves[0].x, last.curves[0].x, progress);
        let mut y = blend(first.curves[0].y, last.curves[0].y, progress);
        for v in 0..first.curves.len() {
            let a = &first.curves[v];
            let b = &last.curves[v];
            let c = &sample.curves[v];
            if !matches(x, c.x) || !matches(y, c.y) {
                return None;
            }
            if a.line {
                x += blend(a.ex - a.x, b.ex - b.x, progress);
                y += blend(a.ey - a.y, b.ey - b.y, progress);
            } else {
                x += blend(a.cx - a.x, b.cx - b.x, progress);
                y += blend(a.cy - a.y, b.cy - b.y, progress);
                if !matches(x, c.cx) || !matches(y, c.cy) {
                    return None;
                }
                x += blend(a.ex - a.cx, b.ex - b.cx, progress);
                y += blend(a.ey - a.cy, b.ey - b.cy, progress);
            }
            if !matches(x, c.ex) || !matches(y, c.ey) {
                return None;
            }
        }
    }
    Some(-ease)
}

fn find_tween<S: std::hash::BuildHasher>(
    indices: &[usize],
    samples: &BTreeMap<usize, MorphSample>,
    instance_starts: &HashSet<i32, S>,
    start: usize,
    duration_at: &dyn Fn(usize) -> usize,
) -> Option<Match> {
    let first = samples.get(&indices[start])?;
    let mut end = start;
    let mut direction = 0_i32;
    while end + 1 < indices.len() {
        let next_index = indices[end + 1];
        let Some(next) = samples.get(&next_index) else {
            break;
        };
        let previous = &samples[&indices[end]];
        let change = next.ratio.cmp(&previous.ratio) as i32;
        if next.character_id != first.character_id
            || next.tx != first.tx
            || next.ty != first.ty
            || next.curves.len() != first.curves.len()
            || instance_starts.contains(&i32::try_from(next_index).unwrap_or(i32::MAX))
            || next_index != indices[end] + duration_at(end)
            || (change != 0 && direction != 0 && change != direction)
        {
            break;
        }
        if change != 0 {
            direction = change;
        }
        end += 1;
    }
    while end >= start + 2 {
        if let Some(acceleration) = fit(samples, indices[start], indices[end]) {
            return Some(Match {
                end_pos: end,
                acceleration,
            });
        }
        end -= 1;
    }
    None
}

/// Shape-tween ranges over a sample map
/// (Java `detectRanges`, lines 382-413).
#[must_use]
pub fn detect_ranges<S: std::hash::BuildHasher>(
    samples: &BTreeMap<usize, MorphSample>,
    instance_starts: &HashSet<i32, S>,
) -> Vec<TweenRange> {
    let mut ranges = Vec::new();
    let mut indices: Vec<usize> = Vec::new();
    let mut ends: BTreeMap<usize, usize> = BTreeMap::new();
    let mut previous: Option<&MorphSample> = None;
    let mut previous_frame: i64 = -2;
    for (frame, pose) in samples {
        let frame = *frame;
        let frame_i = i64::try_from(frame).unwrap_or(i64::MAX);
        let restart = match previous {
            None => true,
            Some(prev) => {
                frame_i != previous_frame + 1
                    || instance_starts.contains(&i32::try_from(frame).unwrap_or(i32::MAX))
                    || pose.character_id != prev.character_id
                    || pose.ratio != prev.ratio
                    || pose.tx != prev.tx
                    || pose.ty != prev.ty
            }
        };
        if restart {
            indices.push(frame);
        }
        if let Some(head) = indices.last().copied() {
            ends.insert(head, frame + 1);
        }
        previous = Some(pose);
        previous_frame = frame_i;
    }
    let mut i = 0_usize;
    while i < indices.len() {
        let ends_ref = &ends;
        let duration_at = |pos: usize| -> usize {
            let frame = indices[pos];
            ends_ref[&frame] - frame
        };
        match find_tween(&indices, samples, instance_starts, i, &duration_at) {
            None => i += 1,
            Some(m) => {
                ranges.push(TweenRange {
                    start_position: i32::try_from(indices[i]).unwrap_or(i32::MAX),
                    end_position: i32::try_from(indices[m.end_pos]).unwrap_or(i32::MAX) - 1,
                    shape_tween: true,
                });
                i = m.end_pos;
            }
        }
    }
    ranges
}

fn hint_point(curve: &Curve, tx: i32, ty: i32) -> (f64, f64) {
    (f64::from(curve.x + tx), f64::from(curve.y + ty))
}

/// Apply shape-tween detection to collapsed
/// frames (Java `detect`, lines 330-380):
/// fit spans become one `tweenType="shape"`
/// frame with morph hints and the start pose;
/// the endpoint frame's elements are replaced
/// by the rotated end pose and stays a
/// keyframe.
#[must_use]
pub fn apply_shape_tweens<S: std::hash::BuildHasher>(
    frames: Vec<XflFrame>,
    samples: &BTreeMap<usize, MorphSample>,
    instance_starts: &HashSet<i32, S>,
) -> Vec<XflFrame> {
    if samples.is_empty() || frames.len() < 3 {
        return frames;
    }
    let mut work = frames;
    let indices: Vec<usize> = samples.keys().copied().collect();
    // Frame positions of sampled indices, in order.
    let positions: Vec<usize> = indices
        .iter()
        .filter_map(|index| work.iter().position(|f| &f.index == index))
        .collect();
    let mut out: Vec<XflFrame> = Vec::with_capacity(work.len());
    let mut i = 0_usize;
    // Sample-list cursor aligned with work positions.
    let mut sample_cursor = 0_usize;
    while i < work.len() {
        // Advance sample cursor to this work position if sampled.
        while sample_cursor < positions.len() && positions[sample_cursor] < i {
            sample_cursor += 1;
        }
        let matched = if sample_cursor < positions.len() && positions[sample_cursor] == i {
            let work_ref = &work;
            let duration_at = |sample_pos: usize| -> usize {
                let work_pos = positions[sample_pos];
                usize::try_from(work_ref[work_pos].duration)
                    .unwrap_or(1)
                    .max(1)
            };
            // find_tween expects sample-index positions contiguous in
            // `indices`; contiguity uses frame indices + durations.
            find_tween(
                &indices,
                samples,
                instance_starts,
                sample_cursor,
                &duration_at,
            )
        } else {
            None
        };
        let Some(m) = matched else {
            out.push(work[i].clone());
            i += 1;
            continue;
        };
        let end_work_pos = positions[m.end_pos];
        let first_sample = samples[&indices[sample_cursor]].clone();
        let last_sample = samples[&indices[m.end_pos]].clone();
        let first_index = work[i].index;
        let end_index = work[end_work_pos].index;
        // Endpoint elements become the rotated end pose (Java line 376).
        work[end_work_pos].elements = vec![sample_element(&last_sample)];
        let mut frame = work[i].clone();
        frame.duration = u32::try_from(end_index - first_index).unwrap_or(u32::MAX);
        frame.tween_type = Some("shape".to_string());
        frame
            .raw_attrs
            .insert("keyMode".to_string(), KEY_MODE_SHAPE_TWEEN.to_string());
        frame
            .raw_attrs
            .insert("acceleration".to_string(), m.acceleration.to_string());
        frame.has_morph_hints = true;
        frame.morph_hints = first_sample
            .curves
            .iter()
            .zip(&last_sample.curves)
            .enumerate()
            .map(|(v, (a, b))| MorphHint {
                start_point: Some(hint_point(a, first_sample.tx, first_sample.ty)),
                end_point: Some(hint_point(b, last_sample.tx, last_sample.ty)),
                key: v.to_string(),
                raw_attrs: RawAttrs::new(),
            })
            .collect();
        frame.elements = vec![sample_element(&first_sample)];
        out.push(frame);
        i = end_work_pos; // Endpoint stays as the next keyframe.
    }
    out
}

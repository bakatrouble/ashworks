// SPDX-License-Identifier: LGPL-3.0-or-later
//! Raw morph-shape tween recovery for morphs outside the
//! single-contour sampler (`MorphShapeTween.sample`):
//! consecutive per-frame morph poses collapse into one
//! `tweenType="shape"` span between the first and last pose,
//! with XFL `acceleration` fitted from the placement ratio
//! curve. Non-quadratic ratio curves stay per-frame.

use std::collections::{BTreeMap, HashSet};

use ash_xfl::{Frame as XflFrame, RawAttrs};

use ffdec_swf::types::matrix::Matrix;

use crate::xfl::converter::timeline::KEY_MODE_SHAPE_TWEEN;
use crate::xfl::morph_shape_tween::MorphSample;
use crate::xfl::morph_shape_tween_apply::fit;
use ffdec_swf::numconv::{count_f64, ordering_i32, round_to_i32};

/// One morph-placement sample that the single-contour
/// sampler declined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawMorphSample {
    /// Morph character id.
    pub character_id: i32,
    /// Effective placement ratio (0..=65535).
    pub ratio: i32,
    /// Placement matrix key (all span frames must agree).
    pub matrix_key: MatrixKey,
}

/// Quantized placement matrix tuple for span comparison.
pub type MatrixKey = (u32, u32, u32, u32, i32, i32);

/// Stable matrix key over the linear part and translation.
#[must_use]
pub fn matrix_key(m: &Matrix) -> MatrixKey {
    (
        m.scale_x.to_bits(),
        m.scale_y.to_bits(),
        m.rotate_skew0.to_bits(),
        m.rotate_skew1.to_bits(),
        m.translate_x,
        m.translate_y,
    )
}

fn fit_acceleration(frames: &[&XflFrame], samples: &[RawMorphSample]) -> Option<i32> {
    let first = samples.first()?;
    let last = samples.last()?;
    let start_index = frames.first()?.index;
    let end_index = frames.last()?.index;
    let end_time = end_index.checked_sub(start_index)?;
    if end_time == 0 {
        return None;
    }
    let delta = last.ratio - first.ratio;
    if delta == 0 {
        return None;
    }
    let mut numerator = 0.0_f64;
    let mut denominator = 0.0_f64;
    for (frame, sample) in frames.iter().zip(samples).skip(1).take(samples.len() - 2) {
        let t = count_f64(frame.index - start_index) / count_f64(end_time);
        let q = f64::from(sample.ratio - first.ratio) / f64::from(delta);
        let quad = t * (1.0 - t);
        numerator += quad * (q - t);
        denominator += quad * quad;
    }
    let ease = if denominator == 0.0 {
        0.0
    } else {
        (100.0 * numerator / denominator).round()
    };
    if !(-100.0..=100.0).contains(&ease) {
        return None;
    }
    for (frame, sample) in frames.iter().zip(samples).skip(1).take(samples.len() - 2) {
        let t = count_f64(frame.index - start_index) / count_f64(end_time);
        let q = f64::from(sample.ratio - first.ratio) / f64::from(delta);
        let predicted = t + ease / 100.0 * t * (1.0 - t);
        if (q - predicted).abs() > 0.003 {
            return None;
        }
    }
    Some(-round_to_i32(ease))
}

/// Split morph placement spans and keep either sampled or raw
/// samples per span: a span with any unsampled frame drops all
/// its sampled entries and runs through raw recovery, so one
/// placement sequence produces one shape tween.
#[must_use]
pub fn reconcile_morph_spans<S: std::hash::BuildHasher>(
    raw_all: BTreeMap<usize, RawMorphSample>,
    samples: &mut BTreeMap<usize, MorphSample>,
    instance_starts: &HashSet<i32, S>,
) -> BTreeMap<usize, RawMorphSample> {
    let entries: Vec<(usize, RawMorphSample)> = raw_all.into_iter().collect();
    let mut raw_out = BTreeMap::new();
    let mut i = 0_usize;
    while i < entries.len() {
        let start = i;
        let mut j = i + 1;
        let mut direction = 0_i32;
        while j < entries.len() {
            let (off, current) = entries[j];
            let (prev_off, previous) = entries[j - 1];
            if off != prev_off + 1
                || current.character_id != previous.character_id
                || current.matrix_key != previous.matrix_key
                || instance_starts.contains(&i32::try_from(off).unwrap_or(i32::MAX))
            {
                break;
            }
            let change = ordering_i32(current.ratio.cmp(&previous.ratio));
            if change != 0 {
                if direction != 0 && change != direction {
                    break;
                }
                direction = change;
            }
            j += 1;
        }
        let span_all_sampled = entries[start..j]
            .iter()
            .all(|(offset, _)| samples.contains_key(offset));
        let first = entries[start].0;
        let last = entries[j - 1].0;
        let sampled_path =
            span_all_sampled && j - start >= 3 && fit(samples, first, last).is_some();
        if !sampled_path {
            for (offset, _) in &entries[start..j] {
                samples.remove(offset);
            }
            for (offset, sample) in &entries[start..j] {
                raw_out.insert(*offset, *sample);
            }
        }
        i = j;
    }
    raw_out
}

/// Collapse consecutive raw morph poses into shape-tween
/// keyframes, keeping endpoint frames.
#[must_use]
pub fn apply_raw_morph_tweens<S: std::hash::BuildHasher>(
    frames: Vec<XflFrame>,
    raw: &BTreeMap<usize, RawMorphSample>,
    instance_starts: &HashSet<i32, S>,
) -> Vec<XflFrame> {
    if raw.is_empty() || frames.len() < 2 {
        return frames;
    }
    let mut out = Vec::with_capacity(frames.len());
    let mut pos = 0_usize;
    while pos < frames.len() {
        let Some(start_sample) = raw.get(&frames[pos].index).copied() else {
            out.push(frames[pos].clone());
            pos += 1;
            continue;
        };
        if frames[pos].duration != 1 {
            out.push(frames[pos].clone());
            pos += 1;
            continue;
        }
        let mut end = pos;
        let mut direction = 0_i32;
        while end + 1 < frames.len() && frames[end].duration == 1 {
            let next_frame = &frames[end + 1];
            if next_frame.index
                != frames[end].index + usize::try_from(frames[end].duration).unwrap_or(0)
            {
                break;
            }
            let Some(next) = raw.get(&next_frame.index).copied() else {
                break;
            };
            if next.character_id != start_sample.character_id
                || next.matrix_key != start_sample.matrix_key
            {
                break;
            }
            if instance_starts.contains(&i32::try_from(next_frame.index).unwrap_or(i32::MAX)) {
                break;
            }
            let prev = raw[&frames[end].index];
            let change = ordering_i32(next.ratio.cmp(&prev.ratio));
            if change == 0 || (direction != 0 && change != direction) {
                break;
            }
            if change != 0 {
                direction = change;
            }
            end += 1;
        }
        if end > pos {
            let slice: Vec<&XflFrame> = frames[pos..=end].iter().collect();
            let samples: Vec<RawMorphSample> = frames[pos..=end]
                .iter()
                .filter_map(|frame| raw.get(&frame.index).copied())
                .collect();
            if samples.len() == slice.len()
                && let Some(acceleration) = fit_acceleration(&slice, &samples)
            {
                let mut tween = frames[pos].clone();
                tween.duration = u32::try_from(frames[end].index.saturating_sub(frames[pos].index))
                    .unwrap_or(u32::MAX)
                    .max(1);
                tween.tween_type = Some("shape".to_string());
                tween
                    .raw_attrs
                    .insert("keyMode".to_string(), KEY_MODE_SHAPE_TWEEN.to_string());
                tween
                    .raw_attrs
                    .insert("acceleration".to_string(), acceleration.to_string());
                tween.has_morph_hints = false;
                tween.morph_hints.clear();
                tween.stored_morph = None;
                tween.motion_object = None;
                // Keep the start frame's raw attrs (labels, scripts) but
                // drop tween-free leftover keyMode already overwritten.
                if tween.raw_attrs.is_empty() {
                    tween.raw_attrs = RawAttrs::new();
                }
                out.push(tween);
                pos = end;
                continue;
            }
        }
        out.push(frames[pos].clone());
        pos += 1;
    }
    out
}

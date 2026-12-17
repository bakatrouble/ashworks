// SPDX-License-Identifier: LGPL-3.0-or-later
//! Classic-tween recovery from sampled
//! symbol instances (Java
//! `ClassicTweenDetector`, `ClassicTweenDetector.java:39-359`
//! sample/run/loop core), ported onto the
//! shared flex-xfl frame model instead of
//! Java's XML-string samples. Only replaces
//! samples which can be reproduced by a
//! single classic tween, allowing SWF
//! quantization.
//!
//! The motion-object fit branch (Java lines
//! 180-185, signature at 42-93) runs after a
//! failed classic fit when a frame rate and
//! registration point are available; spans
//! only fitting a motion object become
//! `tweenType="motion object"` frames with a
//! flex-xfl `MotionObject` payload. The
//! compatible-layer rule (Java
//! `compatibleLayerTweens`, lines 255-295)
//! drops motion spans when the layer also
//! contains classic tweens (shape-tween spans
//! join that check with the morph slice).
//! Frame eligibility maps Java's XML attr
//! count to the model (`raw_attrs` holds only
//! `keyMode` on collapsed frames). Budget
//! charging is per sample read in the fits
//! (slice A `consume` convention).

use std::collections::{HashMap, HashSet};

use flex_xfl::{ElementKind, Frame as XflFrame, TimelineElement};

use crate::flash::xfl::classic_tween_fit::fit;
use crate::flash::xfl::filter_tween_detector::{FilterChannel, normalize_identity, read};
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

/// Tween frame range (Java `TweenRange`,
/// `flash/timeline/TweenRange.java`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TweenRange {
    /// Start frame (zero-based).
    pub start_position: i32,
    /// End frame (zero-based).
    pub end_position: i32,
    /// Whether this range describes interpolation of a morph shape
    /// (Java `TweenRange.shapeTween`).
    pub shape_tween: bool,
}

/// Recovered tween payload (classic fit or
/// motion-object fit).
#[derive(Debug, Clone, PartialEq)]
pub enum DetectedKind {
    /// Classic tween with XFL acceleration
    /// (opposite sign to SWF ease).
    Classic {
        /// Acceleration value.
        acceleration: i32,
    },
    /// Motion-object span payload.
    Motion {
        /// AnimationCore model.
        object: flex_xfl::MotionObject,
    },
}

/// One recovered tween (sample-range form
/// used by `apply_classic_tweens`).
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedTween {
    /// First sample index in the frame list.
    pub start: usize,
    /// Endpoint sample index.
    pub end: usize,
    /// Recovered payload.
    pub kind: DetectedKind,
}

/// Sampled instance state (Java
/// `ClassicTweenDetector.Sample`).
#[derive(Debug, Clone)]
pub struct Sample {
    /// Frame index.
    pub index: i32,
    /// Frame duration.
    pub duration: i32,
    /// Identity element (matrix/color/filters
    /// stripped), `None` when ineligible.
    pub identity: Option<TimelineElement>,
    /// Translation, two scales, two axis
    /// angles, color multipliers/offsets, then
    /// filter channels (Java `values[14]` base).
    pub values: Vec<f64>,
    /// Matrix components `[a, b, c, d]`.
    pub matrix: [f64; 4],
    /// Recognized filter channels.
    pub filters: Vec<FilterChannel>,
}

/// Build a sample from a collapsed frame
/// (Java `readSample`, lines 297-359).
#[must_use]
pub fn read_sample(frame: &XflFrame) -> Sample {
    let index = i32::try_from(frame.index).unwrap_or(i32::MAX);
    let duration = i32::try_from(frame.duration).unwrap_or(i32::MAX);
    let mut sample = Sample {
        index,
        duration,
        identity: None,
        values: vec![0.0; 14],
        matrix: [1.0, 0.0, 0.0, 1.0],
        filters: Vec::new(),
    };
    // Java: keyMode==NORMAL and <=3 frame attrs
    // (index/duration/keyMode); model frames
    // carry index/duration as fields.
    if frame.raw_attrs.get("keyMode").map(String::as_str) != Some("9728")
        || frame.raw_attrs.len() > 1
        || frame.script.is_some()
        || frame.elements.len() != 1
    {
        return sample;
    }
    let element = &frame.elements[0];
    if element.kind != ElementKind::SymbolInstance {
        return sample;
    }
    let m = element.matrix.unwrap_or_default();
    let det = m.a * m.d - m.b * m.c;
    // A collapsed axis has no recoverable angle.
    if det == 0.0 {
        return sample;
    }
    sample.matrix = [m.a, m.b, m.c, m.d];
    sample.values[0] = m.tx;
    sample.values[1] = m.ty;
    sample.values[2] = m.a.hypot(m.b);
    // Reflection goes into the Y scale.
    sample.values[3] = m.c.hypot(m.d).copysign(det);
    sample.values[4] = m.b.atan2(m.a);
    sample.values[5] = (-m.c / sample.values[3]).atan2(m.d / sample.values[3]);
    if let Some(color) = &element.color {
        sample.values[6] = color.red_multiplier.unwrap_or(1.0);
        sample.values[7] = color.green_multiplier.unwrap_or(1.0);
        sample.values[8] = color.blue_multiplier.unwrap_or(1.0);
        sample.values[9] = color.alpha_multiplier.unwrap_or(1.0);
        sample.values[10] = color.red_offset.unwrap_or(0.0);
        sample.values[11] = color.green_offset.unwrap_or(0.0);
        sample.values[12] = color.blue_offset.unwrap_or(0.0);
        sample.values[13] = color.alpha_offset.unwrap_or(0.0);
    } else {
        sample.values[6] = 1.0;
        sample.values[7] = 1.0;
        sample.values[8] = 1.0;
        sample.values[9] = 1.0;
    }
    let mut identity = element.clone();
    identity.matrix = None;
    identity.color = None;
    identity.raw_attrs.remove("centerPoint3DX");
    identity.raw_attrs.remove("centerPoint3DY");
    if let Some(filters) = read(&element.filters)
        && !filters.is_empty()
    {
        let Some(last) = filters.last() else {
            return sample;
        };
        let width = last.offset + last.values.len();
        sample.values.resize(width, 0.0);
        for filter in &filters {
            sample.values[filter.offset..filter.offset + filter.values.len()]
                .copy_from_slice(&filter.values);
        }
        identity = normalize_identity(&identity, &filters);
        sample.filters = filters;
    }
    sample.identity = Some(identity);
    sample
}

/// Detect classic tweens over model frames
/// (Java `detectRanges`, lines 64-69 + loop
/// core 124-251 minus the motion branch).
///
/// # Errors
/// [`BudgetExhausted`] when the work budget
/// runs out; callers keep frames unchanged.
/// Quality outside `0..=100` yields empty
/// (the converter validates settings first).
#[must_use]
pub fn detect_ranges<S: std::hash::BuildHasher, T: std::hash::BuildHasher>(
    frames: &[XflFrame],
    instance_starts: &HashSet<i32, S>,
    quality: i32,
    frame_rate: f64,
    registration_points: &HashMap<String, (f64, f64), T>,
) -> Vec<TweenRange> {
    detect_tweens(
        frames,
        instance_starts,
        quality,
        frame_rate,
        registration_points,
    )
    .map_or_else(
        |_| Vec::new(),
        |tweens| {
            tweens
                .iter()
                .map(|tween| {
                    let start = frames[tween.start].index;
                    let end = frames[tween.end].index;
                    // Classic ranges end at the final interpolated frame
                    // (end.index - 1); motion spans include the endpoint
                    // sample (duration = span + 1, Java lines 207-208).
                    let end_position = match tween.kind {
                        DetectedKind::Classic { .. } => i32::try_from(end).unwrap_or(i32::MAX) - 1,
                        DetectedKind::Motion { .. } => i32::try_from(end).unwrap_or(i32::MAX),
                    };
                    TweenRange {
                        start_position: i32::try_from(start).unwrap_or(i32::MAX),
                        end_position,
                        shape_tween: false,
                    }
                })
                .collect()
        },
    )
}

/// Detect classic tweens, returning sample
/// ranges (see `detect_ranges`).
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
pub fn detect_tweens<S: std::hash::BuildHasher, T: std::hash::BuildHasher>(
    frames: &[XflFrame],
    instance_starts: &HashSet<i32, S>,
    quality: i32,
    frame_rate: f64,
    registration_points: &HashMap<String, (f64, f64), T>,
) -> Result<Vec<DetectedTween>, BudgetExhausted> {
    if !(0..=100).contains(&quality) || quality == 0 {
        return Ok(Vec::new());
    }
    let mut samples: Vec<Sample> = frames.iter().map(read_sample).collect();
    unwrap_angles(&mut samples);
    let run_ends = compute_run_ends(&samples, instance_starts);
    let indices: Vec<i64> = samples.iter().map(|s| i64::from(s.index)).collect();
    let mut budget = TweenDetectionBudget::new(quality, samples.len());
    let mut tweens = Vec::new();
    let mut start = 0_usize;
    let mut motion_cache = crate::flash::xfl::motion_tween_segments::FitCache::new();
    let mut cached_run_end: Option<usize> = None;
    while start < samples.len() {
        let limit = run_ends[start];
        if cached_run_end != Some(limit) {
            motion_cache = crate::flash::xfl::motion_tween_segments::FitCache::new();
            cached_run_end = Some(limit);
        }
        let mut end = budget.last_candidate(&indices, start, limit);
        let mut found: Option<DetectedKind> = None;
        // At least two intermediate samples are
        // required to distinguish a tween from an
        // arbitrary change between adjacent keyframes.
        while end >= start + 3 {
            if let Some(acceleration) = fit(&samples, start, end, &mut budget)? {
                found = Some(DetectedKind::Classic { acceleration });
                break;
            }
            if frame_rate > 0.0
                && let Some(point) = samples[start]
                    .identity
                    .as_ref()
                    .and_then(|identity| {
                        identity
                            .library_item_ref
                            .as_ref()
                            .or(identity.name.as_ref())
                    })
                    .and_then(|name| registration_points.get(name))
                && let Some(object) = crate::flash::xfl::motion_tween_detector::fit(
                    &samples,
                    start,
                    end,
                    frame_rate,
                    *point,
                    &mut motion_cache,
                    &mut budget,
                )?
            {
                found = Some(DetectedKind::Motion { object });
                break;
            }
            end -= 1;
        }
        match found {
            Some(kind @ DetectedKind::Classic { .. }) => {
                tweens.push(DetectedTween { start, end, kind });
                start = end; // Keep the endpoint as a keyframe.
            }
            Some(kind @ DetectedKind::Motion { .. }) => {
                tweens.push(DetectedTween { start, end, kind });
                start = end + 1; // Motion spans consume the endpoint.
            }
            None => start += 1,
        }
    }
    Ok(tweens)
}

fn unwrap_angles(samples: &mut [Sample]) {
    for i in 1..samples.len() {
        let (prev, next) = samples.split_at_mut(i);
        let previous = &prev[i - 1];
        let next = &mut next[0];
        if let (Some(a), Some(b)) = (&previous.identity, &next.identity)
            && a == b
        {
            for axis in 4..6 {
                next.values[axis] += ((previous.values[axis] - next.values[axis])
                    / (2.0 * std::f64::consts::PI))
                    .round_ties_even()
                    * 2.0
                    * std::f64::consts::PI;
            }
        }
    }
}

fn compute_run_ends<S: std::hash::BuildHasher>(
    samples: &[Sample],
    instance_starts: &HashSet<i32, S>,
) -> Vec<usize> {
    let mut run_ends = vec![0_usize; samples.len()];
    for i in (0..samples.len()).rev() {
        run_ends[i] = i;
        if i + 1 < samples.len() {
            let current = &samples[i];
            let next = &samples[i + 1];
            if current.duration == 1
                && current.identity.is_some()
                && next.identity.is_some()
                && next.index == current.index + current.duration
                && !instance_starts.contains(&next.index)
                && current.identity == next.identity
            {
                run_ends[i] = run_ends[i + 1];
            }
        }
    }
    run_ends
}

pub use super::classic_tween_apply::apply_classic_tweens;

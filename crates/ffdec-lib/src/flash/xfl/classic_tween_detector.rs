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
//! Deviations (documented): the motion-object
//! fit branch (`MotionTweenDetector.fit`,
//! `compatibleLayerTweens`) is deferred with
//! the motion slice — spans that only fit a
//! motion object stay explicit keyframes.
//! Frame eligibility maps Java's XML attr
//! count to the model (`raw_attrs` holds only
//! `keyMode` on collapsed frames). Budget
//! charging is per sample read in the fits
//! (slice A `consume` convention).

use std::collections::{HashMap, HashSet};

use flex_xfl::{ElementKind, Frame as XflFrame, Matrix2d, TimelineElement};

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
}

/// One recovered classic tween (sample-range
/// form used by `apply_classic_tweens`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectedTween {
    /// First sample index in the frame list.
    pub start: usize,
    /// Endpoint sample index (kept as keyframe).
    pub end: usize,
    /// XFL acceleration (opposite sign to SWF ease).
    pub acceleration: i32,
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
pub fn detect_ranges<S: std::hash::BuildHasher>(
    frames: &[XflFrame],
    instance_starts: &HashSet<i32, S>,
    quality: i32,
) -> Vec<TweenRange> {
    detect_tweens(frames, instance_starts, quality).map_or_else(
        |_| Vec::new(),
        |tweens| {
            tweens
                .iter()
                .map(|tween| {
                    let start = frames[tween.start].index;
                    let end = frames[tween.end].index;
                    TweenRange {
                        start_position: i32::try_from(start).unwrap_or(i32::MAX),
                        end_position: i32::try_from(end).unwrap_or(i32::MAX) - 1,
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
pub fn detect_tweens<S: std::hash::BuildHasher>(
    frames: &[XflFrame],
    instance_starts: &HashSet<i32, S>,
    quality: i32,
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
    while start < samples.len() {
        let limit = run_ends[start];
        let mut end = budget.last_candidate(&indices, start, limit);
        let mut acceleration = None;
        // At least two intermediate samples are
        // required to distinguish a tween from an
        // arbitrary change between adjacent keyframes.
        while end >= start + 3 {
            acceleration = fit(&samples, start, end, &mut budget)?;
            if acceleration.is_some() {
                break;
            }
            end -= 1;
        }
        if let Some(acceleration) = acceleration {
            tweens.push(DetectedTween {
                start,
                end,
                acceleration,
            });
            start = end; // Keep the endpoint as a keyframe.
        } else {
            start += 1;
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

/// Apply classic-tween detection to collapsed
/// depth frames (Java XML rewrite, lines
/// 233-250): each fit span becomes one
/// `tweenType="motion"` frame with
/// `acceleration`/`motionTweenScale` attrs and
/// classic `keyMode`; the endpoint stays a
/// keyframe. Returns frames unchanged when
/// quality is 0, there are fewer than 4
/// samples, or the budget is exhausted.
#[must_use]
pub fn apply_classic_tweens<S: std::hash::BuildHasher>(
    frames: Vec<XflFrame>,
    instance_starts: &HashSet<i32, S>,
    quality: i32,
) -> Vec<XflFrame> {
    if quality == 0 || frames.len() < 4 {
        return frames;
    }
    let Ok(tweens) = detect_tweens(&frames, instance_starts, quality) else {
        return frames;
    };
    if tweens.is_empty() {
        return frames;
    }
    let by_start: HashMap<usize, DetectedTween> = tweens.iter().map(|t| (t.start, *t)).collect();
    let mut out: Vec<XflFrame> = Vec::with_capacity(frames.len());
    let mut i = 0_usize;
    while i < frames.len() {
        if let Some(tween) = by_start.get(&i) {
            let mut frame = frames[i].clone();
            frame.duration =
                u32::try_from(frames[tween.end].index - frames[i].index).unwrap_or(u32::MAX);
            frame.tween_type = Some("motion".to_string());
            frame.raw_attrs.insert(
                "keyMode".to_string(),
                crate::flash::xfl::converter::timeline::KEY_MODE_CLASSIC_TWEEN.to_string(),
            );
            frame
                .raw_attrs
                .insert("acceleration".to_string(), tween.acceleration.to_string());
            frame
                .raw_attrs
                .insert("motionTweenScale".to_string(), "true".to_string());
            let first = &frames[i];
            let last = &frames[tween.end];
            let rotated = |f: &XflFrame| -> bool {
                f.elements
                    .first()
                    .and_then(|e| e.matrix)
                    .is_some_and(|m: Matrix2d| m.b != 0.0 || m.c != 0.0)
            };
            if rotated(first) || rotated(last) {
                frame
                    .raw_attrs
                    .insert("motionTweenRotate".to_string(), "auto".to_string());
            }
            out.push(frame);
            i = tween.end; // Keep the endpoint as a keyframe.
        } else {
            out.push(frames[i].clone());
            i += 1;
        }
    }
    out
}

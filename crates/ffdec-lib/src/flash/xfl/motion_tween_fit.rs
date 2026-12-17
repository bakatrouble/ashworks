// SPDX-License-Identifier: LGPL-3.0-or-later
//! Motion channel fits (Java
//! `MotionTweenDetector` helpers:
//! `channelValue` / `tolerance` /
//! `fitQuadratic` / `fitDualQuadratic` /
//! `fitNativePolynomial` / `fitNativeWave` /
//! `matchesChannel` / `evaluateChannel` /
//! `progress`, lines 604-1051 subset).

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::filter_tween_detector;
use crate::flash::xfl::motion_tween_segments::Segment;
use crate::flash::xfl::native_time_map::NativeTimeMap;
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

pub(crate) const POSITION_TOLERANCE: f64 = 0.051;
pub(crate) const MATRIX_TOLERANCE: f64 = 2.0 / 65536.0;

/// Canonical channel value (Java
/// `channelValue`): component 5 (Skew_X) is
/// the Y-minus-X axis angle difference.
#[must_use]
pub fn channel_value(sample: &Sample, component: usize) -> f64 {
    if component == 5 {
        sample.values.get(5).copied().unwrap_or(0.0) - sample.values.get(4).copied().unwrap_or(0.0)
    } else {
        sample.values.get(component).copied().unwrap_or(0.0)
    }
}

/// Per-component tolerance (Java `tolerance`).
#[must_use]
pub fn tolerance(component: usize, sample: &Sample) -> f64 {
    if component < 2 {
        return POSITION_TOLERANCE;
    }
    if component < 4 {
        return MATRIX_TOLERANCE;
    }
    if component < 6 {
        let sx = sample.values.get(2).copied().unwrap_or(0.0);
        return if component == 4 {
            MATRIX_TOLERANCE / sx
        } else {
            let sy = sample.values.get(3).copied().unwrap_or(0.0);
            MATRIX_TOLERANCE * (1.0 / sx + 1.0 / sy.abs())
        };
    }
    if component >= 14 {
        // Java FilterTweenDetector.tolerance(sample, component).
        for filter in &sample.filters {
            if component >= filter.offset && component < filter.offset + filter.values.len() {
                return filter_tween_detector::tolerance(filter, component);
            }
        }
        1.0
    } else if component < 10 {
        1.0 / 256.0
    } else {
        1.0
    }
}

/// Dual-basis progress (Java `progress(t,
/// strength)`, line 935).
#[must_use]
pub fn dual_progress(t: f64, strength: i32) -> f64 {
    let basis = (if t < 0.5 { t } else { 1.0 - t }) * (1.0 - 2.0 * t);
    t + f64::from(strength) / 100.0 * basis
}

/// Cubic Bezier evaluation (Java `evaluate`).
#[must_use]
pub fn evaluate(curve: &[f64; 4], t: f64) -> f64 {
    let u = 1.0 - t;
    u * u * u * curve[0]
        + 3.0 * u * u * t * curve[1]
        + 3.0 * u * t * t * curve[2]
        + t * t * t * curve[3]
}

fn evaluate_with_map(curve: &[f64; 4], map: Option<&NativeTimeMap>, t: f64) -> f64 {
    evaluate(curve, map.map_or(t, |m| m.progress(t)))
}

/// Channel evaluation with segments or a
/// native map (Java `evaluateChannel`).
#[must_use]
pub fn evaluate_channel(
    curve: &[f64; 4],
    map: Option<&NativeTimeMap>,
    segments: Option<&[Segment]>,
    t: f64,
) -> f64 {
    let Some(segments) = segments else {
        return evaluate_with_map(curve, map, t);
    };
    for segment in segments {
        if t <= segment.end + 1e-12 {
            let local = (t - segment.start) / (segment.end - segment.start);
            return evaluate(&segment.curve, local);
        }
    }
    segments.last().map_or(curve[3], |s| s.curve[3])
}

/// Whether a curve reproduces every held
/// frame of a channel (Java `matchesChannel`).
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
#[allow(
    clippy::needless_range_loop,
    reason = "frame-position arithmetic mirrors the Java loops"
)]
pub fn matches_channel(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    curve: &[f64; 4],
    strength: i32,
    budget: &mut TweenDetectionBudget,
) -> Result<bool, BudgetExhausted> {
    let first_frame = samples[start].index;
    let duration = samples[end].index - first_frame;
    for f in start..=end {
        budget.consume(1)?;
        let sample = &samples[f];
        let last_frame = if f == end {
            sample.index
        } else {
            sample.index + sample.duration - 1
        };
        for frame in sample.index..=last_frame {
            #[allow(clippy::cast_precision_loss, reason = "frame positions as f64")]
            let t = f64::from(frame - first_frame) / f64::from(duration);
            let predicted = evaluate(curve, dual_progress(t, strength));
            if (channel_value(sample, component) - predicted).abs() > tolerance(component, sample) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Position match with native-map rounding
/// (Java `matchesPosition`).
#[must_use]
pub fn matches_position(actual: f64, predicted: f64, map: Option<&NativeTimeMap>) -> bool {
    if let Some(map) = map
        && (map.type_.is_wave() || map.type_.is_polynomial())
    {
        return ((actual * 20.0).round() - (predicted * 20.0).round()).abs() <= 1.0;
    }
    (actual - predicted).abs() <= POSITION_TOLERANCE
}

/// Quadratic strength fit (Java
/// `fitQuadratic`); `None` when inconsistent.
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
#[allow(
    clippy::needless_range_loop,
    clippy::cast_possible_truncation,
    clippy::similar_names,
    reason = "mirrors the Java quadratic strength intersection"
)]
pub fn fit_quadratic(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<i32>, BudgetExhausted> {
    let begin = channel_value(&samples[start], component);
    let delta = channel_value(&samples[end], component) - begin;
    if delta.abs() < 4.0 * tolerance(component, &samples[start]) {
        return Ok(None);
    }
    let first_frame = samples[start].index;
    let duration = samples[end].index - first_frame;
    let mut lower = -100.0_f64;
    let mut upper = 100.0_f64;
    let mut sum_hh = 0.0;
    let mut sum_hy = 0.0;
    for f in start..=end {
        budget.consume(1)?;
        let sample = &samples[f];
        let last = if f == end {
            sample.index
        } else {
            sample.index + sample.duration - 1
        };
        for frame in sample.index..=last {
            #[allow(clippy::cast_precision_loss, reason = "frame positions as f64")]
            let t = f64::from(frame - first_frame) / f64::from(duration);
            let h = delta * t * (1.0 - t) / 100.0;
            let residual = channel_value(sample, component) - begin - delta * t;
            let error = tolerance(component, sample);
            if h.abs() < 1e-12 {
                if residual.abs() > error {
                    return Ok(None);
                }
                continue;
            }
            let a = (residual - error) / h;
            let b = (residual + error) / h;
            lower = lower.max(a.min(b));
            upper = upper.min(a.max(b));
            if lower > upper {
                return Ok(None);
            }
            sum_hh += h * h;
            sum_hy += h * residual;
        }
    }
    let minimum = lower.ceil();
    let maximum = upper.floor();
    if minimum > maximum || sum_hh == 0.0 {
        return Ok(None);
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "strength bounded by [-100, 100]"
    )]
    let strength = (sum_hy / sum_hh).round() as i32;
    Ok(Some(strength.clamp(minimum as i32, maximum as i32)))
}

/// Dual-quadratic strength fit (Java
/// `fitDualQuadratic`).
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
#[allow(
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::needless_range_loop,
    clippy::similar_names,
    reason = "mirrors the Java dual-quadratic intersection"
)]
pub fn fit_dual_quadratic(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<i32>, BudgetExhausted> {
    let begin = channel_value(&samples[start], component);
    let finish = channel_value(&samples[end], component);
    if (finish - begin).abs() < tolerance(component, &samples[start]) {
        return Ok(None);
    }
    let mut minimum = -100.0_f64;
    let mut maximum = 100.0_f64;
    let mut sum_hh = 0.0;
    let mut sum_hy = 0.0;
    let first_frame = samples[start].index;
    let duration = samples[end].index - first_frame;
    for f in start..=end {
        budget.consume(1)?;
        let sample = &samples[f];
        let last_frame = if f == end {
            sample.index
        } else {
            sample.index + sample.duration - 1
        };
        for frame in sample.index..=last_frame {
            #[allow(clippy::cast_precision_loss, reason = "frame positions as f64")]
            let t = f64::from(frame - first_frame) / f64::from(duration);
            let h =
                (finish - begin) * (if t < 0.5 { t } else { 1.0 - t }) * (1.0 - 2.0 * t) / 100.0;
            let residual = channel_value(sample, component) - begin - (finish - begin) * t;
            let tol = tolerance(component, sample);
            if h.abs() < 1e-12 {
                if residual.abs() > tol {
                    return Ok(None);
                }
                continue;
            }
            let a = (residual - tol) / h;
            let b = (residual + tol) / h;
            minimum = minimum.max(a.min(b));
            maximum = maximum.min(a.max(b));
            if minimum > maximum {
                return Ok(None);
            }
            sum_hh += h * h;
            sum_hy += h * residual;
        }
    }
    let lower = minimum.ceil();
    let upper = maximum.floor();
    if lower > upper || sum_hh == 0.0 {
        return Ok(None);
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "strength bounded by [-100, 100]"
    )]
    let strength = (sum_hy / sum_hh).round() as i32;
    let strength = strength.clamp(lower as i32, upper as i32);
    let curve = [
        begin,
        begin + (finish - begin) / 3.0,
        begin + 2.0 * (finish - begin) / 3.0,
        finish,
    ];
    if matches_channel(samples, start, end, component, &curve, strength, budget)? {
        Ok(Some(strength))
    } else {
        Ok(None)
    }
}

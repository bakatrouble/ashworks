// SPDX-License-Identifier: LGPL-3.0-or-later
//! Alpha-only motion fit (Java
//! `MotionTweenDetector.fitAlpha`, lines
//! 1080-1237): recover whole-percent alpha
//! endpoints under dual-quadratic easing.

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_fit::dual_progress;
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

/// Recovered alpha curve (Java `AlphaCurve`).
#[derive(Debug, Clone, Copy)]
pub struct AlphaCurve {
    /// Dual-quadratic strength.
    pub strength: i32,
    /// Begin percent.
    pub begin: f64,
    /// Finish percent.
    pub finish: f64,
    /// Squared residual error.
    pub error: f64,
}

/// Fit an alpha-only fade (Java `fitAlpha`).
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
pub fn fit_alpha(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<AlphaCurve>, BudgetExhausted> {
    let first = &samples[start];
    let duration = samples[end].index - first.index;
    if duration < 9 || end - start < 7 {
        return Ok(None);
    }
    let change = samples[end].values.get(9).copied().unwrap_or(0.0)
        - first.values.get(9).copied().unwrap_or(0.0);
    if change.abs() < 0.1 {
        return Ok(None);
    }
    let width = first.values.len();
    let mut offsets: Vec<i32> = Vec::new();
    let mut percentages: Vec<i32> = Vec::new();
    let mut previous = first.values[9];
    for (offset, sample) in samples[start..=end].iter().enumerate() {
        let i = start + offset;
        budget.consume(1)?;
        for component in 0..width {
            if component != 9 && (sample.values[component] - first.values[component]).abs() > 1e-9 {
                return Ok(None);
            }
        }
        let value = sample.values[9];
        if (value - previous) * change < 0.0 || !(0.0..=1.0).contains(&value) {
            return Ok(None);
        }
        previous = value;
        #[expect(clippy::cast_possible_truncation, reason = "percent in 0..=100")]
        let percent = (value * 100.0).round() as i32;
        if !same_quantized(
            (f64::from(percent) * 256.0 / 100.0).round(),
            (value * 256.0).round(),
        ) {
            return Ok(None);
        }
        let first_frame = sample.index - first.index;
        let last_frame = if i == end {
            first_frame
        } else {
            first_frame + sample.duration - 1
        };
        offsets.push(first_frame);
        percentages.push(percent);
        if last_frame != first_frame {
            offsets.push(last_frame);
            percentages.push(percent);
        }
    }
    let count = offsets.len();
    let (lower, upper) = alpha_bounds(&percentages);
    let duration_f = f64::from(duration);
    let mut best: Option<AlphaCurve> = None;
    for strength in -100_i32..=100 {
        if strength.abs() < 10 {
            continue;
        }
        let progress: Vec<f64> = offsets
            .iter()
            .map(|offset| dual_progress(f64::from(*offset) / duration_f, strength))
            .collect();
        let Some((minimum_slope, maximum_slope)) =
            slope_bounds(&progress, &lower, &upper, count, budget)?
        else {
            continue;
        };
        let Some(candidate) = fit_strength(
            strength,
            &progress,
            &lower,
            &upper,
            count,
            minimum_slope,
            maximum_slope,
        ) else {
            continue;
        };
        if best.as_ref().is_none_or(|b| candidate.error < b.error) {
            best = Some(candidate);
        }
    }
    Ok(best)
}

/// Percent bounds per offset sample.
fn alpha_bounds(percentages: &[i32]) -> (Vec<f64>, Vec<f64>) {
    let mut lower: Vec<f64> = Vec::with_capacity(percentages.len());
    let mut upper: Vec<f64> = Vec::with_capacity(percentages.len());
    for percent in percentages {
        lower.push(f64::from(*percent));
        upper.push(if *percent == 100 {
            100.0
        } else {
            f64::from(*percent) + 1.0 - 0.001
        });
    }
    (lower, upper)
}

/// Feasible slope range for one strength's progress
/// curve; `None` when infeasible.
fn slope_bounds(
    progress: &[f64],
    lower: &[f64],
    upper: &[f64],
    count: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<(f64, f64)>, BudgetExhausted> {
    let mut minimum_slope = f64::NEG_INFINITY;
    let mut maximum_slope = f64::INFINITY;
    let mut feasible = true;
    for i in 0..count {
        budget.consume(i64::try_from(count).unwrap_or(i64::MAX))?;
        if !feasible {
            break;
        }
        for j in 0..count {
            let delta = progress[j] - progress[i];
            let bound = upper[j] - lower[i];
            if delta > 1e-12 {
                maximum_slope = maximum_slope.min(bound / delta);
            } else if delta < -1e-12 {
                minimum_slope = minimum_slope.max(bound / delta);
            } else if bound < 0.0 {
                feasible = false;
                break;
            }
            if minimum_slope > maximum_slope + 1e-9 {
                feasible = false;
                break;
            }
        }
    }
    if !feasible {
        return Ok(None);
    }
    Ok(Some((minimum_slope, maximum_slope)))
}

/// Exact quantized-value equality (256ths round trip).
#[expect(
    clippy::float_cmp,
    reason = "alpha interval search with exact quantization checks"
)]
fn same_quantized(a: f64, b: f64) -> bool {
    a == b
}

/// Least-squares alpha fit for one strength;
/// `None` when the quantized error check fails.
fn fit_strength(
    strength: i32,
    progress: &[f64],
    lower: &[f64],
    upper: &[f64],
    count: usize,
    minimum_slope: f64,
    maximum_slope: f64,
) -> Option<AlphaCurve> {
    let count_f = f64::from(u32::try_from(count).unwrap_or(u32::MAX));
    let (mut horizontal_moment, mut vertical_moment, mut horizontal_square, mut cross_moment) =
        (0.0, 0.0, 0.0, 0.0);
    for f in 0..count {
        let x = progress[f];
        let y = lower[f].midpoint(upper[f]);
        horizontal_moment += x;
        vertical_moment += y;
        horizontal_square += x * x;
        cross_moment += x * y;
    }
    let slope_ls = (cross_moment - horizontal_moment * vertical_moment / count_f)
        / (horizontal_square - horizontal_moment * horizontal_moment / count_f);
    let slope = slope_ls.clamp(minimum_slope, maximum_slope);
    let mut minimum_intercept = f64::NEG_INFINITY;
    let mut maximum_intercept = f64::INFINITY;
    for f in 0..count {
        minimum_intercept = minimum_intercept.max(lower[f] - slope * progress[f]);
        maximum_intercept = maximum_intercept.min(upper[f] - slope * progress[f]);
    }
    let mut intercept = (vertical_moment - slope * horizontal_moment) / count_f;
    intercept = intercept.clamp(minimum_intercept, maximum_intercept);
    // Prefer exact whole-percent endpoints when feasible.
    let rounded_begin = intercept.round();
    let rounded_finish = (intercept + slope).round();
    let whole_fits = (0..count).all(|f| {
        let value = rounded_begin + (rounded_finish - rounded_begin) * progress[f];
        value >= lower[f] - 1e-8 && value <= upper[f] + 1e-8
    });
    let (mut intercept, mut slope) = (intercept, slope);
    if whole_fits {
        intercept = rounded_begin;
        slope = rounded_finish - rounded_begin;
    }
    let mut feasible = true;
    let mut error = 0.0;
    for f in 0..count {
        let value = intercept + slope * progress[f];
        let multiplier = ((value + 1e-8).floor() * 256.0 / 100.0).round();
        let expected = (lower[f] * 256.0 / 100.0).round();
        if !same_quantized(multiplier, expected) {
            feasible = false;
            break;
        }
        let residual = value - lower[f].midpoint(upper[f]);
        error += residual * residual;
    }
    if !feasible {
        return None;
    }
    Some(AlphaCurve {
        strength,
        begin: intercept,
        finish: intercept + slope,
        error,
    })
}

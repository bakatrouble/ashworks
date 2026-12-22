// SPDX-License-Identifier: LGPL-3.0-or-later
//! Classic-tween easing fits (Java
//! `ClassicTweenDetector.fit` / `fitRotated` /
//! `nativeSin`, `ClassicTweenDetector.java:361-523`)
//! over model samples from
//! `super::classic_tween_detector::Sample`.

use crate::flash::xfl::filter_tween_detector;
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

use super::classic_tween_detector::Sample;
use std::f64::consts::PI;

pub(crate) const MATRIX_TOLERANCE: f64 = 2.0 / 65536.0;
/// Position tolerance (Java `POSITION_TOLERANCE`).
pub(crate) const POSITION_TOLERANCE: f64 = 0.051;
const MULTIPLIER_TOLERANCE: f64 = 1.0 / 256.0;

fn charge(budget: &mut TweenDetectionBudget) -> Result<(), BudgetExhausted> {
    budget.consume(1)
}

/// Non-rotated classic fit (Java `fit`
/// non-rotated branch): intersect easing
/// intervals allowed by quantized samples.
///
/// # Errors
/// [`BudgetExhausted`] when the work budget
/// runs out (Java tracked-list charging,
/// approximated per sample read).
pub fn fit(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<i32>, BudgetExhausted> {
    let first = &samples[start].values;
    let last = &samples[end].values;
    let width = match fit_gates(samples, start, end, budget, first, last)? {
        FitGate::Done(result) => return result,
        FitGate::Width(width) => width,
    };
    // Intersect the easing intervals allowed by
    // the quantized samples.
    let Some((minimum_ease, maximum_ease)) =
        ease_interval(samples, start, end, budget, first, last, width)?
    else {
        return Ok(None);
    };
    let ease = minimum_ease.midpoint(maximum_ease).round();
    if ease < minimum_ease - 1e-7 || ease > maximum_ease + 1e-7 {
        return Ok(None);
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "ease bounded by [-100, 100]"
    )]
    let ease_i = ease as i32;
    if !verify_tween(samples, start, end, budget, (first, last, width), ease)? {
        return Ok(None);
    }
    // XFL acceleration has the opposite sign to
    // SWF progress easing (Java `return -ease`).
    Ok(Some(-ease_i))
}

/// Gate outcome of [`fit`].
enum FitGate {
    Done(Result<Option<i32>, BudgetExhausted>),
    Width(usize),
}

/// Pre-fit gates of [`fit`].
fn fit_gates(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
    first: &[f64],
    last: &[f64],
) -> Result<FitGate, BudgetExhausted> {
    // Animated filters need native motion-object
    // channels, not an implicit classic tween.
    let values: Vec<&[f64]> = samples.iter().map(|s| s.values.as_slice()).collect();
    if filter_tween_detector::changing(&values, start, end) {
        return Ok(FitGate::Done(Ok(None)));
    }
    // Native CS6 classic tweens also distort
    // rotated/skewed matrices; use the rotated fit.
    for sample in &samples[start..=end] {
        charge(budget)?;
        if sample.matrix[1] != 0.0 || sample.matrix[2] != 0.0 {
            return Ok(FitGate::Done(fit_rotated(samples, start, end, budget)));
        }
    }
    for sample in &samples[start..end] {
        charge(budget)?;
        if sample.duration != 1 {
            return Ok(FitGate::Done(Ok(None)));
        }
    }
    // Automatic rotation uses the shortest path.
    if (last[4] - first[4]).abs() >= PI || (last[5] - first[5]).abs() >= PI {
        return Ok(FitGate::Done(Ok(None)));
    }
    let width = first.len().min(last.len());
    let mut largest_change = 0.0_f64;
    for i in 0..width {
        let tolerance = if i < 2 {
            POSITION_TOLERANCE
        } else if i < 6 {
            MATRIX_TOLERANCE
        } else if i < 10 {
            MULTIPLIER_TOLERANCE
        } else {
            1.0
        };
        let change = (last[i] - first[i]).abs() / tolerance;
        if change > largest_change {
            largest_change = change;
        }
    }
    if largest_change < 4.0 {
        return Ok(FitGate::Done(Ok(None)));
    }
    Ok(FitGate::Width(width))
}

/// Easing-interval intersection of [`fit`].
fn ease_interval(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
    first: &[f64],
    last: &[f64],
    width: usize,
) -> Result<Option<(f64, f64)>, BudgetExhausted> {
    let mut minimum_ease = -100.0_f64;
    let mut maximum_ease = 100.0_f64;
    for (offset, sample) in samples[start + 1..end].iter().enumerate() {
        let f = start + 1 + offset;
        charge(budget)?;
        #[expect(clippy::cast_precision_loss, reason = "sample positions as f64")]
        let t = (f - start) as f64 / (end - start) as f64;
        let q = t * (1.0 - t) / 100.0;
        for i in 0..width {
            let tolerance = if i < 2 {
                POSITION_TOLERANCE
            } else if i < 4 {
                2.0 * MATRIX_TOLERANCE
            } else if i < 6 {
                2.0 * MATRIX_TOLERANCE / sample.values[i - 2]
            } else if i < 10 {
                MULTIPLIER_TOLERANCE
            } else {
                1.0
            };
            let delta = last[i] - first[i];
            let difference = sample.values[i] - first[i] - delta * t;
            if delta.abs() < 1e-12 {
                if difference.abs() > tolerance {
                    return Ok(None);
                }
                continue;
            }
            let lower = (difference - tolerance) / (delta * q);
            let upper = (difference + tolerance) / (delta * q);
            minimum_ease = minimum_ease.max(lower.min(upper));
            maximum_ease = maximum_ease.min(lower.max(upper));
            if minimum_ease > maximum_ease {
                return Ok(None);
            }
        }
    }
    Ok(Some((minimum_ease, maximum_ease)))
}

/// Sample verification of [`fit`].
fn verify_tween(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
    first_last_width: (&[f64], &[f64], usize),
    ease: f64,
) -> Result<bool, BudgetExhausted> {
    let (first, last, width) = first_last_width;
    for (offset, sample) in samples[start + 1..end].iter().enumerate() {
        let f = start + 1 + offset;
        charge(budget)?;
        #[expect(clippy::cast_precision_loss, reason = "sample positions as f64")]
        let t = (f - start) as f64 / (end - start) as f64;
        let progress = t + ease / 100.0 * t * (1.0 - t);
        for i in 0..width {
            if (2..6).contains(&i) {
                continue;
            }
            let expected = first[i] + (last[i] - first[i]) * progress;
            let tolerance = if i < 2 {
                POSITION_TOLERANCE
            } else if i < 10 {
                MULTIPLIER_TOLERANCE
            } else {
                1.0
            };
            if (sample.values[i] - expected).abs() > tolerance {
                return Ok(false);
            }
        }
        let angle4 = expected_scale(first, last, 4, progress);
        let angle5 = expected_scale(first, last, 5, progress);
        let matrix = [
            expected_scale(first, last, 2, progress) * angle4.cos(),
            expected_scale(first, last, 2, progress) * angle4.sin(),
            -expected_scale(first, last, 3, progress) * angle5.sin(),
            expected_scale(first, last, 3, progress) * angle5.cos(),
        ];
        for i in 0..4 {
            if (sample.matrix[i] - matrix[i]).abs() > MATRIX_TOLERANCE {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn expected_scale(first: &[f64], last: &[f64], index: usize, progress: f64) -> f64 {
    first[index] + (last[index] - first[index]) * progress
}

/// Rotated classic fit (Java `fitRotated`):
/// brute-force the integer ease minimizing
/// error within tolerances.
///
/// # Errors
/// [`BudgetExhausted`] when the work budget
/// runs out.
pub fn fit_rotated(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<i32>, BudgetExhausted> {
    let first = &samples[start];
    let last = &samples[end];
    let rotation = last.values[4] - first.values[4];
    if rotation.abs() >= PI {
        return Ok(None);
    }
    for (offset, sample) in samples[start..=end].iter().enumerate() {
        let f = start + offset;
        charge(budget)?;
        if sample.values[3] <= 0.0
            || (f < end && sample.duration != 1)
            || (sample.matrix[0] * sample.matrix[2] + sample.matrix[1] * sample.matrix[3]).abs()
                > 4.0 / 65536.0 * sample.values[2] * sample.values[3]
        {
            return Ok(None);
        }
    }
    let width = first.values.len().min(last.values.len());
    let span = f64::from(last.index - first.index);
    let mut best: Option<i32> = None;
    let mut best_error = f64::INFINITY;
    for ease in -100_i32..=100 {
        charge(budget)?;
        let mut error = 0.0_f64;
        let mut valid = true;
        //  early skip (identical result and
        // identical budget charges): once this ease
        // is invalid, or its accumulated error can
        // no longer beat `best_error` (error only
        // grows), the remaining frames cannot change
        // the outcome — skip their math but keep
        // charging per frame exactly as before.
        let mut alive = true;
        for sample in &samples[start + 1..end] {
            charge(budget)?;
            if !alive {
                continue;
            }
            let t = f64::from(sample.index - first.index) / span;
            let p = t + f64::from(ease) / 100.0 * t * (1.0 - t);
            let sx = first.values[2] + (last.values[2] - first.values[2]) * p;
            let sy = first.values[3] + (last.values[3] - first.values[3]) * p;
            let degrees = (first.values[4] + rotation * p).to_degrees();
            let sin = native_sin(degrees);
            let cos = native_sin(90.0 - degrees);
            let matrix = [sx * cos, sx * sin, -sy * sin, sy * cos];
            for i in 0..4 {
                let difference = matrix[i] - sample.matrix[i];
                valid &= difference.abs() <= MATRIX_TOLERANCE;
                error += difference * difference / (MATRIX_TOLERANCE * MATRIX_TOLERANCE);
            }
            for i in 0..width {
                if (2..6).contains(&i) {
                    continue;
                }
                let predicted = first.values[i] + (last.values[i] - first.values[i]) * p;
                let difference = if i < 2 {
                    (predicted * 20.0).round() - (sample.values[i] * 20.0).round()
                } else {
                    predicted - sample.values[i]
                };
                let tolerance = if i < 2 {
                    1.0
                } else if i < 10 {
                    MULTIPLIER_TOLERANCE
                } else {
                    1.0
                };
                valid &= difference.abs() <= tolerance;
                error += difference * difference / (tolerance * tolerance);
            }
            if !valid || error >= best_error {
                alive = false;
            }
        }
        if valid && error < best_error {
            best_error = error;
            best = Some(-ease);
        }
    }
    Ok(best)
}

/// Quarter-degree sine table: the
/// 1441 values `sin(k * 0.25°)` for `k in 0..=1440`
/// computed once with the same `to_radians().sin()`
/// the Java port called per sample (entry 1440 is
/// `sin(360°)`, matching the unwrapped upper knot).
fn native_sin_table() -> &'static [f64; 1441] {
    static TABLE: std::sync::OnceLock<[f64; 1441]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut table = [0.0_f64; 1441];
        for (index, value) in table.iter_mut().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "quarter-degree index is exact in f64 below 1441"
            )]
            let degrees = index as f64 / 4.0;
            *value = degrees.to_radians().sin();
        }
        table
    })
}

/// CS6 quarter-degree sine interpolation
/// (Java `nativeSin`, lines 518-523).
#[must_use]
pub fn native_sin(degrees: f64) -> f64 {
    let degrees = (degrees % 360.0 + 360.0) % 360.0;
    let lower = (degrees * 4.0).floor() / 4.0;
    let table = native_sin_table();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "normalized degrees give a quarter index in 0..1440"
    )]
    let index = (lower * 4.0) as usize;
    let a = table[index];
    a + (degrees - lower) * (table[index + 1] - a)
}

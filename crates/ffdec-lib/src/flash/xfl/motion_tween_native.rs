// SPDX-License-Identifier: LGPL-3.0-or-later
//! Native polynomial/wave TimeMap recovery
//! (Java `fitNativePolynomial` /
//! `fitNativeWave`, lines 647-748).

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_fit::{channel_value, matches_position, tolerance};
use crate::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

/// Recover a native polynomial TimeMap at
/// strength 50 (Java `fitNativePolynomial`).
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
#[allow(
    clippy::needless_range_loop,
    reason = "frame-position arithmetic mirrors the Java loops"
)]
pub fn fit_native_polynomial(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<NativeTimeMap>, BudgetExhausted> {
    if end - start < 10 {
        return Ok(None);
    }
    let first_frame = samples[start].index;
    let intervals = samples[end].index - first_frame;
    let begin = channel_value(&samples[start], component);
    let delta = channel_value(&samples[end], component) - begin;
    if delta.abs() < 4.0 * tolerance(component, &samples[start]) {
        return Ok(None);
    }
    for type_ in [
        TimeMapType::Cubic,
        TimeMapType::Quartic,
        TimeMapType::Quintic,
        TimeMapType::DualCubic,
        TimeMapType::DualQuartic,
        TimeMapType::DualQuintic,
    ] {
        let map = NativeTimeMap::new(type_, 50);
        let mut valid = true;
        for f in start..=end {
            budget.consume(1)?;
            if !valid {
                break;
            }
            let sample = &samples[f];
            let last_frame = if f == end {
                sample.index
            } else {
                sample.index + sample.duration - 1
            };
            for frame in sample.index..=last_frame {
                #[allow(clippy::cast_precision_loss, reason = "frame positions as f64")]
                let t = f64::from(frame - first_frame) / f64::from(intervals);
                let predicted = begin + delta * map.progress(t);
                let actual = channel_value(sample, component);
                let ok = if component < 2 {
                    matches_position(actual, predicted, Some(&map))
                } else {
                    (actual - predicted).abs() <= tolerance(component, sample)
                };
                if !ok {
                    valid = false;
                    break;
                }
            }
        }
        if valid {
            return Ok(Some(map));
        }
    }
    Ok(None)
}

/// Recovered native wave (Java `NativeCurve`).
#[derive(Debug, Clone, Copy)]
pub struct NativeCurve {
    /// Native map.
    pub map: NativeTimeMap,
    /// Endpoint delta from begin.
    pub delta: f64,
}

/// Recover native wave endpoint (Java
/// `fitNativeWave`).
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
#[allow(
    clippy::too_many_lines,
    reason = "mirrors the Java native wave interval search"
)]
#[allow(clippy::similar_names, reason = "mirrors the Java sumPV/sumPP names")]
#[allow(
    clippy::needless_range_loop,
    reason = "frame-position arithmetic mirrors the Java loops"
)]
pub fn fit_native_wave(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<NativeCurve>, BudgetExhausted> {
    if end - start < 10 {
        return Ok(None);
    }
    let first_frame = samples[start].index;
    let intervals = samples[end].index - first_frame;
    let begin = channel_value(&samples[start], component);
    for type_ in [
        TimeMapType::Spring,
        TimeMapType::Bounce,
        TimeMapType::BounceIn,
    ] {
        for strength in [1_i32, 2, 3, 4, 5, 6, 8] {
            let map = NativeTimeMap::with_intervals(type_, strength, intervals);
            let mut lower = f64::NEG_INFINITY;
            let mut upper = f64::INFINITY;
            let mut sum_pv = 0.0;
            let mut sum_pp = 0.0;
            let mut valid = true;
            for f in start..=end {
                budget.consume(1)?;
                if !valid {
                    break;
                }
                let sample = &samples[f];
                let last_frame = if f == end {
                    sample.index
                } else {
                    sample.index + sample.duration - 1
                };
                let value = channel_value(sample, component) - begin;
                let error = if component < 2 {
                    0.075
                } else {
                    tolerance(component, sample)
                };
                for frame in sample.index..=last_frame {
                    #[allow(clippy::cast_precision_loss, reason = "frame positions as f64")]
                    let t = f64::from(frame - first_frame) / f64::from(intervals);
                    let p = map.progress(t);
                    if p.abs() < 1e-12 {
                        if value.abs() > error {
                            valid = false;
                            break;
                        }
                    } else {
                        let a = (value - error) / p;
                        let b = (value + error) / p;
                        lower = lower.max(a.min(b));
                        upper = upper.min(a.max(b));
                        if lower > upper {
                            valid = false;
                            break;
                        }
                    }
                    sum_pv += p * value;
                    sum_pp += p * p;
                }
            }
            if valid && sum_pp > 0.0 {
                let mut delta = (sum_pv / sum_pp).clamp(lower, upper);
                // Prefer recoverable SWF-grid endpoints.
                let unit = if component < 2 {
                    20.0
                } else if component < 4 {
                    65536.0
                } else {
                    0.0
                };
                if unit != 0.0 {
                    let rounded = ((begin + delta) * unit).round() / unit - begin;
                    if (lower..=upper).contains(&rounded) {
                        delta = rounded;
                    }
                }
                return Ok(Some(NativeCurve { map, delta }));
            }
        }
    }
    Ok(None)
}

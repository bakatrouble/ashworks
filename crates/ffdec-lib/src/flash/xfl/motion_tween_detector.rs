// SPDX-License-Identifier: LGPL-3.0-or-later
//! Motion-object tween fitting (Java
//! `MotionTweenDetector.fit`, lines 95-495
//! core), over model samples, producing a
//! flex-xfl `MotionObject` instead of XML.
//! Cubic searches shared via `FitCache`
//! while shortening the same candidate tween.
//!
//! Deviations (documented): held-endpoint
//! wave expansion clones samples (Java copies
//! XML-backed samples); budget charging is
//! per sample read in the fit loops (//! `consume` convention) plus the alpha
//! search's per-pair charge.

use ash_xfl::MotionObject;

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_alpha::fit_alpha;
use crate::flash::xfl::motion_tween_build::VerifyChannelsInputs;
use crate::flash::xfl::motion_tween_build::build_motion_object;
use crate::flash::xfl::motion_tween_build::native_strengths;
use crate::flash::xfl::motion_tween_build::verify_channels;
use crate::flash::xfl::motion_tween_build::{BuildMotionObjectInputs, BuildMotionObjectOutputs};
use crate::flash::xfl::motion_tween_build::{is_constant, is_linear};
use crate::flash::xfl::motion_tween_detector_component::{
    ComponentFit, ComponentOutcome, FrameSpan, fit_component,
};
use crate::flash::xfl::motion_tween_fit::{channel_value, tolerance};
use crate::flash::xfl::motion_tween_fit_inputs::FitSamplesInputs;
use crate::flash::xfl::motion_tween_native::{NativeCurve, fit_native_wave};
use crate::flash::xfl::motion_tween_segments::{FitCache, Segment};
use crate::flash::xfl::motion_tween_write::{
    AlphaMotionObjectInputs, alpha_motion_object, sampled_transform,
};
use crate::flash::xfl::native_time_map::NativeTimeMap;
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};
use crate::numconv::exact_eq;

pub fn fit(
    samples: &[Sample],
    start: usize,
    end: usize,
    frame_rate: f64,
    registration_point: (f64, f64),
    cache: &mut FitCache,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<MotionObject>, BudgetExhausted> {
    fit_samples(FitSamplesInputs {
        samples,
        start,
        end,
        frame_rate,
        registration_point,
        cache,
        budget,
        wave_only: false,
    })
}

/// Float inequality of the fit comparisons
/// (single justified `float_cmp` site).
pub(crate) fn float_differs(a: f64, b: f64) -> bool {
    !exact_eq(a, b)
}

/// Held-endpoint wave expansion: retries the fit
/// over the expanded range and keeps a native
/// wave result.
fn held_endpoint_full(
    samples: &[Sample],
    start: usize,
    end: usize,
    frame_rate: f64,
    registration_point: (f64, f64),
    budget: &mut TweenDetectionBudget,
) -> Result<Option<MotionObject>, BudgetExhausted> {
    let endpoint = &samples[end];
    if endpoint.duration > 1
        && budget.includes(
            i64::from(samples[start].index),
            i64::from(endpoint.index) + i64::from(endpoint.duration) - 1,
        )
    {
        // A quantized native wave may end in a
        // coalesced flat tail; try the full hold
        // before shortening the native map.
        let mut expanded: Vec<Sample> = samples[..=end].to_vec();
        let dur = expanded[end].duration;
        expanded[end].duration -= 1;
        let mut last = expanded[end].clone();
        last.index += dur - 1;
        last.duration = 1;
        expanded.push(last);
        let mut fresh = FitCache::new();
        if let Some(full) = fit_samples(FitSamplesInputs {
            samples: &expanded,
            start,
            end: end + 1,
            frame_rate,
            registration_point,
            cache: &mut fresh,
            budget,
            wave_only: true,
        })? && full
            .time_maps
            .iter()
            .any(|m| matches!(m.type_name.as_str(), "Spring" | "Bounce" | "BounceIn"))
        {
            return Ok(Some(full));
        }
    }
    Ok(None)
}

/// Sampled-transform scan; `None` when a skewed
/// sample has no sampled transform.
fn sampled_transform_scan(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<bool>, BudgetExhausted> {
    let mut sampled_transform_flag = false;
    for sample in &samples[start..=end] {
        budget.consume(1)?;
        sampled_transform_flag |=
            float_differs(sample.matrix[1], 0.0) || float_differs(sample.matrix[2], 0.0);
    }
    if sampled_transform_flag {
        for sample in &samples[start..=end] {
            if sampled_transform(sample).is_none() {
                return Ok(None);
            }
        }
    }
    Ok(Some(sampled_transform_flag))
}

/// Fills native-wave curves for changing
/// components (wave-only retry range).
fn fill_waves(
    samples: &[Sample],
    start: usize,
    end: usize,
    budget: &mut TweenDetectionBudget,
    waves: &mut [Option<NativeCurve>],
) -> Result<bool, BudgetExhausted> {
    let mut has_wave = false;
    for (component, wave) in waves.iter_mut().enumerate() {
        let begin = channel_value(&samples[start], component);
        let mut changing = false;
        for sample in &samples[start + 1..=end] {
            budget.consume(1)?;
            changing = float_differs(channel_value(sample, component), begin);
            if changing {
                break;
            }
        }
        if changing {
            *wave = fit_native_wave(samples, start, end, component, budget)?;
            has_wave |= wave.is_some();
        }
    }
    Ok(has_wave)
}

/// Cheap cubic classification candidates (before
/// the full least-squares pass).
fn cubic_candidates(
    samples: &[Sample],
    start: usize,
    end: usize,
    width: usize,
    span: FrameSpan,
    budget: &mut TweenDetectionBudget,
) -> Result<Vec<bool>, BudgetExhausted> {
    // Cheap cubic classification before the
    // full least-squares pass.
    let left = start + (end - start) / 3;
    let right = start + 2 * (end - start) / 3;
    let t_left = f64::from(samples[left].index - span.first_frame) / f64::from(span.frame_count);
    let t_right = f64::from(samples[right].index - span.first_frame) / f64::from(span.frame_count);
    let left_basis = t_left * (1.0 - t_left);
    let left_slope = left_basis * (2.0 * t_left - 1.0);
    let right_basis = t_right * (1.0 - t_right);
    let right_slope = right_basis * (2.0 * t_right - 1.0);
    let det = left_basis * right_slope - left_slope * right_basis;
    let mut cubic_candidates = vec![true; width];
    for (component, candidate) in cubic_candidates.iter_mut().enumerate() {
        let delta =
            channel_value(&samples[end], component) - channel_value(&samples[start], component);
        let ya = channel_value(&samples[left], component)
            - channel_value(&samples[start], component)
            - delta * t_left;
        let yb = channel_value(&samples[right], component)
            - channel_value(&samples[start], component)
            - delta * t_right;
        let quadratic = (ya * right_slope - yb * left_slope) / det;
        let cubic = (yb * left_basis - ya * right_basis) / det;
        let span_samples = (end - start - 1).min(4);
        for offset in 1..=span_samples {
            for f in [start + offset, end - offset] {
                budget.consume(1)?;
                let t =
                    f64::from(samples[f].index - span.first_frame) / f64::from(span.frame_count);
                let expected = channel_value(&samples[start], component)
                    + delta * t
                    + t * (1.0 - t) * (quadratic + cubic * (2.0 * t - 1.0));
                if (channel_value(&samples[f], component) - expected).abs()
                    > 4.0 * tolerance(component, &samples[f])
                {
                    *candidate = false;
                }
            }
        }
    }
    Ok(cubic_candidates)
}

/// Outcome of the fit prechecks.
enum Precheck {
    Proceed(bool),
    Done(Option<MotionObject>),
    Reject,
}

/// Guards, held-endpoint retry, native-strength
/// check, transform scan, and alpha early-out.
fn precheck(
    samples: &[Sample],
    start: usize,
    end: usize,
    frame_rate: f64,
    registration_point: (f64, f64),
    wave_only: bool,
    budget: &mut TweenDetectionBudget,
) -> Result<Precheck, BudgetExhausted> {
    // Four points always define a cubic; require
    // additional evidence.
    if end - start < 5 || !frame_rate.is_finite() || frame_rate <= 0.0 {
        return Ok(Precheck::Reject);
    }
    let endpoint = &samples[end];
    if !budget.includes(i64::from(samples[start].index), i64::from(endpoint.index)) {
        return Ok(Precheck::Reject);
    }
    if let Some(full) =
        held_endpoint_full(samples, start, end, frame_rate, registration_point, budget)?
    {
        return Ok(Precheck::Done(Some(full)));
    }
    if !native_strengths(samples, start, end) {
        return Ok(Precheck::Reject);
    }
    let Some(sampled_transform_flag) = sampled_transform_scan(samples, start, end, budget)? else {
        return Ok(Precheck::Reject);
    };
    let alpha = fit_alpha(samples, start, end, budget)?;
    if let Some(alpha) = alpha
        && !sampled_transform_flag
    {
        return Ok(Precheck::Done(if wave_only {
            None
        } else {
            Some(alpha_motion_object(&AlphaMotionObjectInputs {
                samples,
                start,
                end,
                frame_rate,
                registration_point,
                alpha_begin: alpha.begin,
                alpha_finish: alpha.finish,
                alpha_strength: alpha.strength,
            }))
        }));
    }
    Ok(Precheck::Proceed(sampled_transform_flag))
}

/// Sampled-position predicate over the fitted
/// X/Y curves and pieces.
fn sampled_position_of(curves: &[[f64; 4]], pieces: &[Option<Vec<Segment>>]) -> bool {
    let x_keys = pieces[0].as_ref().map_or(2, |p| p.len() + 1);
    let y_keys = pieces[1].as_ref().map_or(2, |p| p.len() + 1);
    x_keys == y_keys
        && !is_constant(&curves[0])
        && !is_constant(&curves[1])
        && (pieces[0].is_some()
            || pieces[1].is_some()
            || !is_linear(&curves[0])
            || !is_linear(&curves[1]))
}

fn fit_samples(args: FitSamplesInputs) -> Result<Option<MotionObject>, BudgetExhausted> {
    let FitSamplesInputs {
        samples,
        start,
        end,
        frame_rate,
        registration_point,
        cache,
        budget,
        wave_only,
    } = args;
    let sampled_transform_flag = match precheck(
        samples,
        start,
        end,
        frame_rate,
        registration_point,
        wave_only,
        budget,
    )? {
        Precheck::Proceed(flag) => flag,
        Precheck::Done(object) => return Ok(object),
        Precheck::Reject => return Ok(None),
    };
    let width = samples[start].values.len();
    let mut waves: Vec<Option<NativeCurve>> = vec![None; width.min(14)];
    if wave_only && !fill_waves(samples, start, end, budget, &mut waves)? {
        return Ok(None);
    }
    let span = FrameSpan {
        first_frame: samples[start].index,
        frame_count: samples[end].index - samples[start].index,
    };
    let cubic = cubic_candidates(samples, start, end, width, span, budget)?;
    let mut curves: Vec<[f64; 4]> = vec![[0.0; 4]; width];
    let mut maps: Vec<Option<NativeTimeMap>> = vec![None; width];
    let mut pieces: Vec<Option<Vec<Segment>>> = vec![None; width];
    let mut sampled_colors = [false; 4];
    let mut largest_change = 0.0_f64;
    for (component, ((curve, map), piece)) in curves
        .iter_mut()
        .zip(maps.iter_mut())
        .zip(pieces.iter_mut())
        .enumerate()
    {
        let wave = if wave_only {
            waves.get(component).copied().flatten()
        } else {
            None
        };
        let mut ctx = ComponentFit {
            samples,
            start,
            end,
            budget: &mut *budget,
            cache: &mut *cache,
            wave_only,
            wave,
            cubic_candidate: cubic[component],
        };
        match fit_component(&mut ctx, component, curve, map, piece, &mut largest_change)? {
            ComponentOutcome::Fitted => {}
            ComponentOutcome::Reject => return Ok(None),
        }
    }
    if largest_change < 4.0 {
        return Ok(None);
    }
    let sampled_position = sampled_position_of(&curves, &pieces);
    if !verify_channels(VerifyChannelsInputs {
        samples,
        start,
        end,
        curves: &curves,
        maps: &maps,
        pieces: &pieces,
        sampled_colors: &mut sampled_colors,
        budget,
    })? {
        return Ok(None);
    }
    Ok(Some(build_motion_object(
        sampled_transform_flag,
        &BuildMotionObjectInputs {
            samples,
            start,
            end,
            frame_rate,
            registration_point,
            maps: &maps,
            sampled_colors,
            sampled_position,
        },
        &mut BuildMotionObjectOutputs {
            curves: &mut curves,
            pieces: &mut pieces,
        },
    )))
}

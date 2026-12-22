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

use crate::flash::xfl::motion_tween_build::BuildMotionObjectArgs;
use crate::flash::xfl::motion_tween_build::VerifyChannelsArgs;
use crate::flash::xfl::motion_tween_write::AlphaMotionObjectArgs;
use ash_xfl::MotionObject;

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_alpha::fit_alpha;
use crate::flash::xfl::motion_tween_build::build_motion_object;
use crate::flash::xfl::motion_tween_build::native_strengths;
use crate::flash::xfl::motion_tween_build::verify_channels;
use crate::flash::xfl::motion_tween_build::{is_constant, is_linear};
use crate::flash::xfl::motion_tween_fit::{
    channel_value, fit_dual_quadratic, fit_quadratic, matches_channel, tolerance,
};
use crate::flash::xfl::motion_tween_native::{NativeCurve, fit_native_polynomial, fit_native_wave};
use crate::flash::xfl::motion_tween_segments::{FitCache, Segment, fit_preset, fit_segments};
use crate::flash::xfl::motion_tween_write::{
    alpha_motion_object, constant_curve, sampled_transform,
};
use crate::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

pub fn fit(
    samples: &[Sample],
    start: usize,
    end: usize,
    frame_rate: f64,
    registration_point: (f64, f64),
    cache: &mut FitCache,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<MotionObject>, BudgetExhausted> {
    fit_inner(FitInnerArgs {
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

use crate::flash::xfl::motion_tween_detector_args::FitInnerArgs;

#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::float_cmp,
    reason = "motionTweenDetector.fit orchestration"
)]
fn fit_inner(args: FitInnerArgs<'_, '_, '_>) -> Result<Option<MotionObject>, BudgetExhausted> {
    let FitInnerArgs {
        samples,
        start,
        end,
        frame_rate,
        registration_point,
        cache,
        budget,
        wave_only,
    } = args;
    // Four points always define a cubic; require
    // additional evidence.
    if end - start < 5 || !frame_rate.is_finite() || frame_rate <= 0.0 {
        return Ok(None);
    }
    let endpoint = &samples[end];
    if !budget.includes(i64::from(samples[start].index), i64::from(endpoint.index)) {
        return Ok(None);
    }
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
        if let Some(full) = fit_inner(FitInnerArgs {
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
    if !native_strengths(samples, start, end) {
        return Ok(None);
    }
    let mut sampled_transform_flag = false;
    for sample in &samples[start..=end] {
        budget.consume(1)?;
        sampled_transform_flag |= sample.matrix[1] != 0.0 || sample.matrix[2] != 0.0;
    }
    if sampled_transform_flag {
        for sample in &samples[start..=end] {
            if sampled_transform(sample).is_none() {
                return Ok(None);
            }
        }
    }
    let alpha = fit_alpha(samples, start, end, budget)?;
    if let Some(alpha) = alpha
        && !sampled_transform_flag
    {
        return Ok(if wave_only {
            None
        } else {
            Some(alpha_motion_object(&AlphaMotionObjectArgs {
                samples,
                start,
                end,
                frame_rate,
                registration_point,
                alpha_begin: alpha.begin,
                alpha_finish: alpha.finish,
                alpha_strength: alpha.strength,
            }))
        });
    }
    let width = samples[start].values.len();
    let mut waves: Vec<Option<NativeCurve>> = vec![None; width.min(14)];
    if wave_only {
        let mut has_wave = false;
        for (component, wave) in waves.iter_mut().enumerate() {
            let begin = channel_value(&samples[start], component);
            let mut changing = false;
            for sample in &samples[start + 1..=end] {
                budget.consume(1)?;
                changing = channel_value(sample, component) != begin;
                if changing {
                    break;
                }
            }
            if changing {
                *wave = fit_native_wave(samples, start, end, component, budget)?;
                has_wave |= wave.is_some();
            }
        }
        if !has_wave {
            return Ok(None);
        }
    }
    let first_frame = samples[start].index;
    let frame_count = samples[end].index - first_frame;
    let mut curves: Vec<[f64; 4]> = vec![[0.0; 4]; width];
    let mut maps: Vec<Option<NativeTimeMap>> = vec![None; width];
    let mut pieces: Vec<Option<Vec<Segment>>> = vec![None; width];
    let mut sampled_colors = [false; 4];
    let mut largest_change = 0.0_f64;
    // Cheap cubic classification before the
    // full least-squares pass.
    let left = start + (end - start) / 3;
    let right = start + 2 * (end - start) / 3;
    let t_left = f64::from(samples[left].index - first_frame) / f64::from(frame_count);
    let t_right = f64::from(samples[right].index - first_frame) / f64::from(frame_count);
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
        let span = (end - start - 1).min(4);
        for offset in 1..=span {
            for f in [start + offset, end - offset] {
                budget.consume(1)?;
                let t = f64::from(samples[f].index - first_frame) / f64::from(frame_count);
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
    for (property, ((curve, map), piece)) in curves
        .iter_mut()
        .zip(maps.iter_mut())
        .zip(pieces.iter_mut())
        .enumerate()
    {
        let component = property;
        let begin = channel_value(&samples[start], component);
        let finish = channel_value(&samples[end], component);
        let mut constant = true;
        for sample in &samples[start..=end] {
            budget.consume(1)?;
            let value = channel_value(sample, component);
            constant &= value == begin;
            largest_change =
                largest_change.max((value - begin).abs() / tolerance(component, sample));
        }
        if constant {
            *curve = constant_curve(begin);
            continue;
        }
        if component < 14
            && let Some(strength) = fit_quadratic(samples, start, end, component, budget)?
            && strength != 0
        {
            *map = Some(NativeTimeMap::new(TimeMapType::Quadratic, strength));
            *curve = [
                begin,
                begin + (finish - begin) / 3.0,
                begin + 2.0 * (finish - begin) / 3.0,
                finish,
            ];
            continue;
        }
        if component < 14 {
            if let Some(polynomial) = fit_native_polynomial(samples, start, end, component, budget)?
            {
                *map = Some(polynomial);
                *curve = [
                    begin,
                    begin + (finish - begin) / 3.0,
                    begin + 2.0 * (finish - begin) / 3.0,
                    finish,
                ];
                continue;
            }
            let native = if wave_only {
                waves.get(component).copied().flatten()
            } else {
                fit_native_wave(samples, start, end, component, budget)?
            };
            if let Some(native_curve) = native {
                *map = Some(native_curve.map);
                let delta = native_curve.delta;
                *curve = [
                    begin,
                    begin + delta / 3.0,
                    begin + 2.0 * delta / 3.0,
                    begin + delta,
                ];
                continue;
            }
        }
        if !cubic_candidates[component] {
            if let Some(strength) = fit_dual_quadratic(samples, start, end, component, budget)? {
                *map = Some(NativeTimeMap::new(TimeMapType::DualQuadratic, strength));
            } else {
                let mut segments = fit_preset(samples, start, end, component, budget)?;
                if segments.is_none() {
                    segments = fit_segments(samples, start, end, component, cache, budget)?;
                }
                let Some(segments) = segments else {
                    return Ok(None);
                };
                *piece = Some(segments);
            }
            *curve = [
                begin,
                begin + (finish - begin) / 3.0,
                begin + 2.0 * (finish - begin) / 3.0,
                finish,
            ];
            continue;
        }
        let (
            mut left_basis_sum,
            mut right_basis_sum,
            mut left_slope_sum,
            mut left_residual_sum,
            mut right_residual_sum,
        ) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for sample in &samples[start..end] {
            budget.consume(1)?;
            let value = channel_value(sample, component);
            largest_change =
                largest_change.max((value - begin).abs() / tolerance(component, sample));
            for frame in sample.index..sample.index + sample.duration {
                let t = f64::from(frame - first_frame) / f64::from(frame_count);
                let a = t * (1.0 - t);
                let b = a * (2.0 * t - 1.0);
                let residual = value - begin - (finish - begin) * t;
                left_basis_sum += a * a;
                right_basis_sum += b * b;
                left_slope_sum += a * b;
                left_residual_sum += a * residual;
                right_residual_sum += b * residual;
            }
        }
        let determinant = left_basis_sum * right_basis_sum - left_slope_sum * left_slope_sum;
        let quadratic = (left_residual_sum * right_basis_sum - right_residual_sum * left_slope_sum)
            / determinant;
        let cubic = (right_residual_sum * left_basis_sum - left_residual_sum * left_slope_sum)
            / determinant;
        *curve = [
            begin,
            begin + (finish - begin + quadratic - cubic) / 3.0,
            finish - (finish - begin - quadratic - cubic) / 3.0,
            finish,
        ];
        if !matches_channel(samples, start, end, component, curve, 0, budget)? {
            if let Some(strength) = fit_dual_quadratic(samples, start, end, component, budget)? {
                *map = Some(NativeTimeMap::new(TimeMapType::DualQuadratic, strength));
            } else {
                let mut segments = fit_preset(samples, start, end, component, budget)?;
                if segments.is_none() {
                    segments = fit_segments(samples, start, end, component, cache, budget)?;
                }
                let Some(segments) = segments else {
                    return Ok(None);
                };
                *piece = Some(segments);
            }
            *curve = [
                begin,
                begin + (finish - begin) / 3.0,
                begin + 2.0 * (finish - begin) / 3.0,
                finish,
            ];
        }
    }
    if largest_change < 4.0 {
        return Ok(None);
    }
    let x_keys = pieces[0].as_ref().map_or(2, |p| p.len() + 1);
    let y_keys = pieces[1].as_ref().map_or(2, |p| p.len() + 1);
    let sampled_position = x_keys == y_keys
        && !is_constant(&curves[0])
        && !is_constant(&curves[1])
        && (pieces[0].is_some()
            || pieces[1].is_some()
            || !is_linear(&curves[0])
            || !is_linear(&curves[1]));
    if !verify_channels(VerifyChannelsArgs {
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
    Ok(Some(build_motion_object(BuildMotionObjectArgs {
        samples,
        start,
        end,
        frame_rate,
        registration_point,
        curves: &mut curves,
        maps: &maps,
        pieces: &mut pieces,
        sampled_colors,
        sampled_position,
        sampled_transform_flag,
    })))
}

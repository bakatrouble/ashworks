// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-component curve fitting of
//! `MotionTweenDetector.fit` (split of
//! `motion_tween_detector` for the layout
//! limit).

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_detector::float_differs;
use crate::flash::xfl::motion_tween_fit::{
    channel_value, fit_dual_quadratic, fit_quadratic, matches_channel, tolerance,
};
use crate::flash::xfl::motion_tween_native::{NativeCurve, fit_native_polynomial, fit_native_wave};
use crate::flash::xfl::motion_tween_segments::{FitCache, Segment, fit_preset, fit_segments};
use crate::flash::xfl::motion_tween_write::constant_curve;
use crate::flash::xfl::native_time_map::{NativeTimeMap, TimeMapType};
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

/// Frame-index span of the fit range.
#[derive(Clone, Copy)]
pub(crate) struct FrameSpan {
    pub(crate) first_frame: i32,
    pub(crate) frame_count: i32,
}

/// Per-component fit inputs shared by the
/// component phases.
pub(crate) struct ComponentFit<'a> {
    pub(crate) samples: &'a [Sample],
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) budget: &'a mut TweenDetectionBudget,
    pub(crate) cache: &'a mut FitCache,
    pub(crate) wave_only: bool,
    pub(crate) wave: Option<NativeCurve>,
    pub(crate) cubic_candidate: bool,
}

/// Outcome of fitting one component.
pub(crate) enum ComponentOutcome {
    Fitted,
    Reject,
}

/// Straight-line curve between the endpoints.
fn linear_curve(begin: f64, finish: f64) -> [f64; 4] {
    [
        begin,
        begin + (finish - begin) / 3.0,
        begin + 2.0 * (finish - begin) / 3.0,
        finish,
    ]
}

/// Dual-quadratic or preset/segment fallback;
/// `false` when no segment fit exists.
fn dual_or_segments(
    ctx: &mut ComponentFit<'_>,
    component: usize,
    map: &mut Option<NativeTimeMap>,
    piece: &mut Option<Vec<Segment>>,
) -> Result<bool, BudgetExhausted> {
    if let Some(strength) =
        fit_dual_quadratic(ctx.samples, ctx.start, ctx.end, component, ctx.budget)?
    {
        *map = Some(NativeTimeMap::new(TimeMapType::DualQuadratic, strength));
    } else {
        let mut segments = fit_preset(ctx.samples, ctx.start, ctx.end, component, ctx.budget)?;
        if segments.is_none() {
            segments = fit_segments(
                ctx.samples,
                ctx.start,
                ctx.end,
                component,
                ctx.cache,
                ctx.budget,
            )?;
        }
        let Some(segments) = segments else {
            return Ok(false);
        };
        *piece = Some(segments);
    }
    Ok(true)
}

/// Least-squares cubic curve + largest relative
/// change over the partial range.
fn least_squares(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    span: FrameSpan,
    budget: &mut TweenDetectionBudget,
) -> Result<([f64; 4], f64), BudgetExhausted> {
    let begin = channel_value(&samples[start], component);
    let finish = channel_value(&samples[end], component);
    let mut largest = 0.0_f64;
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
        largest = largest.max((value - begin).abs() / tolerance(component, sample));
        for frame in sample.index..sample.index + sample.duration {
            let t = f64::from(frame - span.first_frame) / f64::from(span.frame_count);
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
    let quadratic =
        (left_residual_sum * right_basis_sum - right_residual_sum * left_slope_sum) / determinant;
    let cubic =
        (right_residual_sum * left_basis_sum - left_residual_sum * left_slope_sum) / determinant;
    Ok((
        [
            begin,
            begin + (finish - begin + quadratic - cubic) / 3.0,
            finish - (finish - begin - quadratic - cubic) / 3.0,
            finish,
        ],
        largest,
    ))
}

/// Fits one component channel.
pub(crate) fn fit_component(
    ctx: &mut ComponentFit<'_>,
    component: usize,
    curve: &mut [f64; 4],
    map: &mut Option<NativeTimeMap>,
    piece: &mut Option<Vec<Segment>>,
    largest_change: &mut f64,
) -> Result<ComponentOutcome, BudgetExhausted> {
    let begin = channel_value(&ctx.samples[ctx.start], component);
    let finish = channel_value(&ctx.samples[ctx.end], component);
    let mut constant = true;
    for sample in &ctx.samples[ctx.start..=ctx.end] {
        ctx.budget.consume(1)?;
        let value = channel_value(sample, component);
        constant &= !float_differs(value, begin);
        *largest_change = largest_change.max((value - begin).abs() / tolerance(component, sample));
    }
    if constant {
        *curve = constant_curve(begin);
        return Ok(ComponentOutcome::Fitted);
    }
    if component < 14
        && let Some(strength) =
            fit_quadratic(ctx.samples, ctx.start, ctx.end, component, ctx.budget)?
        && strength != 0
    {
        *map = Some(NativeTimeMap::new(TimeMapType::Quadratic, strength));
        *curve = linear_curve(begin, finish);
        return Ok(ComponentOutcome::Fitted);
    }
    if component < 14 {
        if let Some(polynomial) =
            fit_native_polynomial(ctx.samples, ctx.start, ctx.end, component, ctx.budget)?
        {
            *map = Some(polynomial);
            *curve = linear_curve(begin, finish);
            return Ok(ComponentOutcome::Fitted);
        }
        let native = if ctx.wave_only {
            ctx.wave
        } else {
            fit_native_wave(ctx.samples, ctx.start, ctx.end, component, ctx.budget)?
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
            return Ok(ComponentOutcome::Fitted);
        }
    }
    if !ctx.cubic_candidate {
        if !dual_or_segments(ctx, component, map, piece)? {
            return Ok(ComponentOutcome::Reject);
        }
        *curve = linear_curve(begin, finish);
        return Ok(ComponentOutcome::Fitted);
    }
    let span = FrameSpan {
        first_frame: ctx.samples[ctx.start].index,
        frame_count: ctx.samples[ctx.end].index - ctx.samples[ctx.start].index,
    };
    let (ls_curve, delta) =
        least_squares(ctx.samples, ctx.start, ctx.end, component, span, ctx.budget)?;
    *largest_change = largest_change.max(delta);
    *curve = ls_curve;
    if !matches_channel(
        ctx.samples,
        ctx.start,
        ctx.end,
        component,
        curve,
        0,
        ctx.budget,
    )? {
        if !dual_or_segments(ctx, component, map, piece)? {
            return Ok(ComponentOutcome::Reject);
        }
        *curve = linear_curve(begin, finish);
    }
    Ok(ComponentOutcome::Fitted)
}

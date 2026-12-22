// SPDX-License-Identifier: LGPL-3.0-or-later
//! Piecewise cubic segment fitting (Java
//! `MotionTweenDetector.Segment` /
//! `SegmentSearch` / `FitCache` /
//! `fitCubicSegment` / `fitSegments` /
//! `fitPreset`, lines 592-903 subset) over
//! model samples.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_fit::{channel_value, matches_channel, tolerance};
use crate::flash::xfl::preset_easing::{FAMILIES, progress as preset_progress};
use crate::flash::xfl::tween_detection_budget::{BudgetExhausted, TweenDetectionBudget};

/// One cubic segment over normalized time
/// `[start, end]` (Java `Segment`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// Segment start (normalized t).
    pub start: f64,
    /// Segment end (normalized t).
    pub end: f64,
    /// Cubic control values.
    pub curve: [f64; 4],
}

/// Cubic searches shared while shortening the
/// same candidate tween (Java `FitCache`).
#[derive(Default)]
pub struct FitCache {
    channels: HashMap<usize, HashMap<usize, SegmentSearch>>,
}

impl FitCache {
    /// New cache (budget charging lives in the
    /// fit functions, Java tracked-list reads).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn search(&mut self, component: usize, start: usize) -> &mut SegmentSearch {
        self.channels
            .entry(component)
            .or_default()
            .entry(start)
            .or_default()
    }
}

/// Per-(component, start) segment search
/// memory (Java `SegmentSearch`).
#[derive(Default)]
pub struct SegmentSearch {
    tested: HashSet<usize>,
    curves: BTreeMap<usize, [f64; 4]>,
}

impl SegmentSearch {
    fn floor_entry(&self, maximum: usize) -> Option<(usize, [f64; 4])> {
        self.curves
            .range(..=maximum)
            .next_back()
            .map(|(k, v)| (*k, *v))
    }

    /// Find a fitting segment ending in
    /// `[minimum, maximum]` (Java `find`).
    ///
    /// # Errors
    /// [`BudgetExhausted`] on budget exhaustion.
    pub fn find(
        &mut self,
        samples: &[Sample],
        start: usize,
        component: usize,
        minimum: usize,
        maximum: usize,
        budget: &mut TweenDetectionBudget,
    ) -> Result<Option<(usize, [f64; 4])>, BudgetExhausted> {
        if maximum < minimum {
            return Ok(None);
        }
        let best = self.floor_entry(maximum);
        // Highest untested index <= maximum.
        let mut next = (minimum..=maximum).rev().find(|i| !self.tested.contains(i));
        while let Some(candidate) = next
            && best.is_none_or(|(key, _)| candidate > key)
        {
            let curve = fit_cubic_segment(samples, start, candidate, component, budget)?;
            self.tested.insert(candidate);
            if let Some(curve) = curve {
                self.curves.insert(candidate, curve);
                return Ok(self.floor_entry(candidate));
            }
            // Next lower untested index.
            next = (minimum..candidate)
                .rev()
                .find(|i| !self.tested.contains(i));
        }
        Ok(match best {
            Some((key, curve)) if key >= minimum => Some((key, curve)),
            _ => None,
        })
    }
}

/// Single cubic segment fit (Java
/// `fitCubicSegment`): third-point quadratic/
/// cubic solve, least-squares refinement,
/// full verification.
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
pub fn fit_cubic_segment(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<[f64; 4]>, BudgetExhausted> {
    let begin = channel_value(&samples[start], component);
    let finish = channel_value(&samples[end], component);
    let first_frame = samples[start].index;
    let duration = f64::from(samples[end].index - first_frame);
    let left = start + (end - start) / 3;
    let right = start + 2 * (end - start) / 3;
    let t_left = f64::from(samples[left].index - first_frame) / duration;
    let t_right = f64::from(samples[right].index - first_frame) / duration;
    let left_basis = t_left * (1.0 - t_left);
    let left_slope = left_basis * (2.0 * t_left - 1.0);
    let right_basis = t_right * (1.0 - t_right);
    let right_slope = right_basis * (2.0 * t_right - 1.0);
    let det = left_basis * right_slope - left_slope * right_basis;
    let ya = channel_value(&samples[left], component) - begin - (finish - begin) * t_left;
    let yb = channel_value(&samples[right], component) - begin - (finish - begin) * t_right;
    let quadratic0 = (ya * right_slope - yb * left_slope) / det;
    let cubic0 = (yb * left_basis - ya * right_basis) / det;
    let span = (end - start).min(4);
    for offset in 1..=span {
        for f in [start + offset, end - offset] {
            budget.consume(1)?;
            let t = f64::from(samples[f].index - first_frame) / duration;
            let value = begin
                + (finish - begin) * t
                + t * (1.0 - t) * (quadratic0 + cubic0 * (2.0 * t - 1.0));
            if (value - channel_value(&samples[f], component)).abs()
                > 4.0 * tolerance(component, &samples[f])
            {
                return Ok(None);
            }
        }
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
        for frame in sample.index..sample.index + sample.duration {
            let t = f64::from(frame - first_frame) / duration;
            let a = t * (1.0 - t);
            let b = a * (2.0 * t - 1.0);
            let residual = channel_value(sample, component) - begin - (finish - begin) * t;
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
    let curve = [
        begin,
        begin + (finish - begin + quadratic - cubic) / 3.0,
        finish - (finish - begin - quadratic - cubic) / 3.0,
        finish,
    ];
    if matches_channel(samples, start, end, component, &curve, 0, budget)? {
        Ok(Some(curve))
    } else {
        Ok(None)
    }
}

/// Piecewise segment chain (Java
/// `fitSegments`): at most 8 segments, each
/// with at least 6 observations.
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
pub fn fit_segments(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    cache: &mut FitCache,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<Vec<Segment>>, BudgetExhausted> {
    if end - start < 10 {
        return Ok(None);
    }
    let first_frame = samples[start].index;
    let duration = f64::from(samples[end].index - first_frame);
    let mut result: Vec<Segment> = Vec::new();
    let mut current = start;
    while current < end && result.len() < 8 {
        let found = {
            let search = cache.search(component, current);
            let best = search.find(
                samples,
                current,
                component,
                (current + 5).max(end),
                end,
                budget,
            )?;
            match best {
                Some(b) => Some(b),
                None => search.find(samples, current, component, current + 5, end - 5, budget)?,
            }
        };
        let Some((finish, curve)) = found else {
            return Ok(None);
        };
        result.push(Segment {
            start: f64::from(samples[current].index - first_frame) / duration,
            end: f64::from(samples[finish].index - first_frame) / duration,
            curve,
        });
        current = finish;
    }
    if current == end && result.len() > 1 {
        Ok(Some(result))
    } else {
        Ok(None)
    }
}

/// Preset-easing recognition (Java
/// `fitPreset`): intersect blend amounts over
/// standard families; emit per-frame segments.
///
/// # Errors
/// [`BudgetExhausted`] on budget exhaustion.
pub fn fit_preset(
    samples: &[Sample],
    start: usize,
    end: usize,
    component: usize,
    budget: &mut TweenDetectionBudget,
) -> Result<Option<Vec<Segment>>, BudgetExhausted> {
    if end - start < 10 {
        return Ok(None);
    }
    let begin = channel_value(&samples[start], component);
    let delta = channel_value(&samples[end], component) - begin;
    if delta.abs() < 4.0 * tolerance(component, &samples[start]) {
        return Ok(None);
    }
    let first_frame = samples[start].index;
    let duration = samples[end].index - first_frame;
    for family in FAMILIES {
        for direction in 0..3 {
            let mut lower = 0.01_f64;
            let mut upper = 1.0_f64;
            let mut matches = true;
            for (offset, sample) in samples[start..=end].iter().enumerate() {
                budget.consume(1)?;
                if !matches {
                    break;
                }
                let last = if start + offset == end {
                    sample.index
                } else {
                    sample.index + sample.duration - 1
                };
                for frame in sample.index..=last {
                    let t = f64::from(frame - first_frame) / f64::from(duration);
                    let h = delta * (preset_progress(family, direction, t) - t);
                    let residual = channel_value(sample, component) - begin - delta * t;
                    let error = tolerance(component, sample);
                    if h.abs() < 1e-12 {
                        matches = residual.abs() <= error;
                    } else {
                        let a = (residual - error) / h;
                        let b = (residual + error) / h;
                        lower = lower.max(a.min(b));
                        upper = upper.min(a.max(b));
                        matches = lower <= upper;
                    }
                    if !matches {
                        break;
                    }
                }
            }
            if !matches {
                continue;
            }
            // Linear handles between exact observations.
            let mut segments = Vec::new();
            for (offset, sample) in samples[start..end].iter().enumerate() {
                let f = start + offset;
                budget.consume(1)?;
                let value = channel_value(sample, component);
                for frame in sample.index..sample.index + sample.duration {
                    let next = if frame + 1 < sample.index + sample.duration {
                        value
                    } else {
                        channel_value(&samples[f + 1], component)
                    };
                    segments.push(Segment {
                        start: f64::from(frame - first_frame) / f64::from(duration),
                        end: f64::from(frame + 1 - first_frame) / f64::from(duration),
                        curve: [
                            value,
                            value + (next - value) / 3.0,
                            value + 2.0 * (next - value) / 3.0,
                            next,
                        ],
                    });
                }
            }
            return Ok(Some(segments));
        }
    }
    Ok(None)
}

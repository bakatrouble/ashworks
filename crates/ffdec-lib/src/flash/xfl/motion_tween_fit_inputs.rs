// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for
//! `motion_tween_detector::fit_samples` (split out for
//! the 400-line layout limit).

use crate::flash::xfl::classic_tween_detector::Sample;
use crate::flash::xfl::motion_tween_segments::FitCache;
use crate::flash::xfl::tween_detection_budget::TweenDetectionBudget;

/// Arguments for [`super::motion_tween_detector::fit_inner`].
pub(crate) struct FitSamplesInputs<'a> {
    pub samples: &'a [Sample],
    pub start: usize,
    pub end: usize,
    pub frame_rate: f64,
    pub registration_point: (f64, f64),
    pub cache: &'a mut FitCache,
    pub budget: &'a mut TweenDetectionBudget,
    pub wave_only: bool,
}

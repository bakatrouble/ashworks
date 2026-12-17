// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHFOCALGRADIENT`.

use super::morph_grad_record::MorphGradRecord;

/// Morph focal gradient (Java `MORPHFOCALGRADIENT`).
#[derive(Debug, Clone, Default)]
pub struct MorphFocalGradient {
    /// Spread mode (Java `spreadMode`).
    pub spread_mode: i32,
    /// Interpolation mode (Java `interpolationMode`).
    pub interpolation_mode: i32,
    /// Gradient records (Java `gradientRecords`).
    pub gradient_records: Vec<MorphGradRecord>,
    /// Start focal point (Java `startFocalPoint`).
    pub start_focal_point: f32,
    /// End focal point (Java `endFocalPoint`).
    pub end_focal_point: f32,
}

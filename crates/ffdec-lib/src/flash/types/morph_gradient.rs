// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHGRADIENT`.

use super::morph_grad_record::MorphGradRecord;

/// Morph gradient (Java `MORPHGRADIENT`).
#[derive(Debug, Clone, Default)]
pub struct MorphGradient {
    /// Spread mode (Java `spreadMode`).
    pub spread_mode: i32,
    /// Interpolation mode (Java `interpolationMode`).
    pub interpolation_mode: i32,
    /// Gradient records (Java `gradientRecords`).
    pub gradient_records: Vec<MorphGradRecord>,
}

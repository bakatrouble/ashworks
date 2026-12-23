// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.FOCALGRADIENT`
//! (Java extends `GRADIENT`).

use super::grad_record::GradRecord;

/// Focal gradient (Java `FOCALGRADIENT`).
#[derive(Debug, Clone, Default)]
pub struct FocalGradient {
    /// Spread mode (Java `GRADIENT.spreadMode`).
    pub spread_mode: i32,
    /// Interpolation mode (Java
    /// `GRADIENT.interpolationMode`).
    pub interpolation_mode: i32,
    /// Gradient records (Java
    /// `GRADIENT.gradientRecords`).
    pub gradient_records: Vec<GradRecord>,
    /// Focal point (Java `focalPoint`, FIXED8).
    pub focal_point: f32,
}

impl PartialEq for FocalGradient {
    fn eq(&self, other: &Self) -> bool {
        // Java FOCALGRADIENT.equals: GRADIENT.equals plus
        // Float.floatToIntBits(focalPoint) comparison.
        self.spread_mode == other.spread_mode
            && self.interpolation_mode == other.interpolation_mode
            && self.gradient_records == other.gradient_records
            && self.focal_point.to_bits() == other.focal_point.to_bits()
    }
}

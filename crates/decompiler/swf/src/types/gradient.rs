// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.GRADIENT`.

use super::grad_record::GradRecord;

/// Gradient (Java `GRADIENT`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gradient {
    /// Spread mode (Java `spreadMode`).
    pub spread_mode: i32,
    /// Interpolation mode (Java `interpolationMode`).
    pub interpolation_mode: i32,
    /// Gradient records (Java `gradientRecords`).
    pub gradient_records: Vec<GradRecord>,
}

impl Gradient {
    /// Pad spread (Java `SPREAD_PAD_MODE`).
    pub const SPREAD_PAD_MODE: i32 = 0;
    /// Reflect spread (Java `SPREAD_REFLECT_MODE`).
    pub const SPREAD_REFLECT_MODE: i32 = 1;
    /// Repeat spread (Java `SPREAD_REPEAT_MODE`).
    pub const SPREAD_REPEAT_MODE: i32 = 2;
    /// Reserved spread (Java `SPREAD_RESERVED`).
    pub const SPREAD_RESERVED: i32 = 3;

    /// RGB interpolation (Java
    /// `INTERPOLATION_RGB_MODE`).
    pub const INTERPOLATION_RGB_MODE: i32 = 0;
    /// Linear RGB interpolation (Java
    /// `INTERPOLATION_LINEAR_RGB_MODE`).
    pub const INTERPOLATION_LINEAR_RGB_MODE: i32 = 1;
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.CONVOLUTIONFILTER`
//! (fields/defaults; image rendering deferred).

use crate::flash::types::rgba::Rgba;

use super::filter::FilterBase;

/// Convolution filter (Java `CONVOLUTIONFILTER`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java fields are individual flag booleans"
)]
#[derive(Debug, Clone)]
pub struct ConvolutionFilter {
    /// Shared base state (Java `FILTER`).
    pub base: FilterBase,
    /// Matrix width (Java `matrixX`, default 3).
    pub matrix_x: i32,
    /// Matrix height (Java `matrixY`, default 3).
    pub matrix_y: i32,
    /// Divisor (Java `divisor`, default 1).
    pub divisor: f32,
    /// Bias (Java `bias`).
    pub bias: f32,
    /// Matrix cells (Java `matrix`, default
    /// identity 3x3).
    pub matrix: Vec<f32>,
    /// Default color (Java `defaultColor`,
    /// transparent black).
    pub default_color: Rgba,
    /// Reserved UB[6] (Java `reserved`).
    pub reserved: i32,
    /// Clamp flag (Java `clamp`, default true).
    pub clamp: bool,
    /// Preserve alpha flag (Java `preserveAlpha`).
    pub preserve_alpha: bool,
}

impl ConvolutionFilter {
    /// Filter id (Java `super(5)`).
    pub const ID: i32 = 5;

    /// Fresh filter (Java field initializer
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: FilterBase::new(Self::ID),
            matrix_x: 3,
            matrix_y: 3,
            divisor: 1.0,
            bias: 0.0,
            matrix: vec![0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
            default_color: Rgba::new(0, 0, 0, 0),
            reserved: 0,
            clamp: true,
            preserve_alpha: false,
        }
    }
}

impl Default for ConvolutionFilter {
    fn default() -> Self {
        Self::new()
    }
}

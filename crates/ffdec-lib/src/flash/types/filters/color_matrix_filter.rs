// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.COLORMATRIXFILTER`
//! (fields/defaults; image rendering deferred).

use super::filter::FilterBase;

/// Color matrix filter (Java `COLORMATRIXFILTER`).
#[derive(Debug, Clone)]
pub struct ColorMatrixFilter {
    /// Shared base state (Java `FILTER`).
    pub base: FilterBase,
    /// 4x5 color matrix (Java `matrix`, default
    /// identity).
    pub matrix: Vec<f32>,
}

impl ColorMatrixFilter {
    /// Filter id (Java `super(6)`).
    pub const ID: i32 = 6;

    /// Fresh filter (Java field initializer:
    /// identity matrix).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: FilterBase::new(Self::ID),
            matrix: vec![
                1.0, 0.0, 0.0, 0.0, 0.0, //
                0.0, 1.0, 0.0, 0.0, 0.0, //
                0.0, 0.0, 1.0, 0.0, 0.0, //
                0.0, 0.0, 0.0, 1.0, 0.0,
            ],
        }
    }
}

impl Default for ColorMatrixFilter {
    fn default() -> Self {
        Self::new()
    }
}

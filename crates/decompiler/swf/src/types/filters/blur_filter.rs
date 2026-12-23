// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.BLURFILTER`
//! (fields/defaults; image rendering deferred).

use super::filter::FilterBase;

/// Blur filter (Java `BLURFILTER`).
#[derive(Debug, Clone)]
pub struct BlurFilter {
    /// Shared base state (Java `FILTER`).
    pub base: FilterBase,
    /// Horizontal blur (Java `blurX`).
    pub blur_x: f64,
    /// Vertical blur (Java `blurY`).
    pub blur_y: f64,
    /// Passes (Java `passes`, default 1).
    pub passes: i32,
    /// Reserved UB[3] (Java `reserved`).
    pub reserved: i32,
}

impl BlurFilter {
    /// Filter id (Java `super(1)`).
    pub const ID: i32 = 1;

    /// Fresh filter (Java field initializer
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: FilterBase::new(Self::ID),
            blur_x: 5.0,
            blur_y: 5.0,
            passes: 1,
            reserved: 0,
        }
    }
}

impl Default for BlurFilter {
    fn default() -> Self {
        Self::new()
    }
}

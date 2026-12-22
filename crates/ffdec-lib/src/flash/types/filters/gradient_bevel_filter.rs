// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.GRADIENTBEVELFILTER`
//! (fields/defaults; image rendering deferred).

use crate::flash::types::rgba::Rgba;

use super::filter::{FilterBase, default_angle};

/// Gradient bevel filter (Java `GRADIENTBEVELFILTER`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "GradientBevelFilter flags byte bits (innerShadow/knockout/compositeSource/onTop) are independent spec fields"
)]
#[derive(Debug, Clone)]
pub struct GradientBevelFilter {
    /// Shared base state (Java `FILTER`).
    pub base: FilterBase,
    /// Gradient colors (Java `gradientColors`).
    pub gradient_colors: Vec<Rgba>,
    /// Gradient ratios (Java `gradientRatio`).
    pub gradient_ratio: Vec<i32>,
    /// Horizontal blur (Java `blurX`).
    pub blur_x: f64,
    /// Vertical blur (Java `blurY`).
    pub blur_y: f64,
    /// Angle (Java `angle`).
    pub angle: f64,
    /// Distance (Java `distance`).
    pub distance: f64,
    /// Strength (Java `strength`).
    pub strength: f32,
    /// Inner shadow flag (Java `innerShadow`,
    /// default true).
    pub inner_shadow: bool,
    /// Knockout flag (Java `knockout`).
    pub knockout: bool,
    /// Composite source flag (Java
    /// `compositeSource`, default true).
    pub composite_source: bool,
    /// On-top flag (Java `onTop`).
    pub on_top: bool,
    /// Passes (Java `passes`, default 1).
    pub passes: i32,
}

impl GradientBevelFilter {
    /// Filter id (Java `super(7)`).
    pub const ID: i32 = 7;

    /// Fresh filter (Java field initializer
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: FilterBase::new(Self::ID),
            gradient_colors: vec![
                Rgba::new(255, 255, 255, 255),
                Rgba::new(255, 0, 0, 0),
                Rgba::new(0, 0, 0, 255),
            ],
            gradient_ratio: vec![0, 128, 255],
            blur_x: 5.0,
            blur_y: 5.0,
            angle: default_angle(),
            distance: 5.0,
            strength: 1.0,
            inner_shadow: true,
            knockout: false,
            composite_source: true,
            on_top: false,
            passes: 1,
        }
    }
}

impl Default for GradientBevelFilter {
    fn default() -> Self {
        Self::new()
    }
}

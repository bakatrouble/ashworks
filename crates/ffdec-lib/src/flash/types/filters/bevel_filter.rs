// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.BEVELFILTER`
//! (fields/defaults; image rendering deferred).

use crate::flash::types::rgba::Rgba;

use super::filter::{FilterBase, default_angle};

/// Bevel filter (Java `BEVELFILTER`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "BevelFilter flags byte: innerShadow/knockout/compositeSource/onTop bits are independent spec fields beside blur/angle/distance"
)]
#[derive(Debug, Clone)]
pub struct BevelFilter {
    /// Shared base state (Java `FILTER`).
    pub base: FilterBase,
    /// Shadow color (Java `shadowColor`, black).
    pub shadow_color: Rgba,
    /// Highlight color (Java `highlightColor`,
    /// white).
    pub highlight_color: Rgba,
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

impl BevelFilter {
    /// Filter id (Java `super(3)`).
    pub const ID: i32 = 3;

    /// Fresh filter (Java field initializer
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: FilterBase::new(Self::ID),
            shadow_color: Rgba::new(0, 0, 0, 255),
            highlight_color: Rgba::new(255, 255, 255, 255),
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

impl Default for BevelFilter {
    fn default() -> Self {
        Self::new()
    }
}

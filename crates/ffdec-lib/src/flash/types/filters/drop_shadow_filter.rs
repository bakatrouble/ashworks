// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.DROPSHADOWFILTER`
//! (fields/defaults; image rendering deferred).

use crate::flash::types::rgba::Rgba;

use super::filter::{FilterBase, default_angle};

/// Drop shadow filter (Java `DROPSHADOWFILTER`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java fields are individual flag booleans"
)]
#[derive(Debug, Clone)]
pub struct DropShadowFilter {
    /// Shared base state (Java `FILTER`).
    pub base: FilterBase,
    /// Shadow color (Java `dropShadowColor`, black).
    pub drop_shadow_color: Rgba,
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
    /// Inner shadow flag (Java `innerShadow`).
    pub inner_shadow: bool,
    /// Knockout flag (Java `knockout`).
    pub knockout: bool,
    /// Composite source flag (Java
    /// `compositeSource`, default true).
    pub composite_source: bool,
    /// Passes (Java `passes`, default 1).
    pub passes: i32,
}

impl DropShadowFilter {
    /// Filter id (Java `super(0)`).
    pub const ID: i32 = 0;

    /// Fresh filter (Java field initializer
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: FilterBase::new(Self::ID),
            drop_shadow_color: Rgba::new(0, 0, 0, 255),
            blur_x: 5.0,
            blur_y: 5.0,
            angle: default_angle(),
            distance: 5.0,
            strength: 1.0,
            inner_shadow: false,
            knockout: false,
            composite_source: true,
            passes: 1,
        }
    }
}

impl Default for DropShadowFilter {
    fn default() -> Self {
        Self::new()
    }
}

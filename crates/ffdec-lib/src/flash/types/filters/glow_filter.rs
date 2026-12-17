// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.GLOWFILTER`
//! (fields/defaults; image rendering deferred).

use crate::flash::types::rgba::Rgba;

use super::filter::FilterBase;

/// Glow filter (Java `GLOWFILTER`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java fields are individual flag booleans"
)]
#[derive(Debug, Clone)]
pub struct GlowFilter {
    /// Shared base state (Java `FILTER`).
    pub base: FilterBase,
    /// Glow color (Java `glowColor`, red).
    pub glow_color: Rgba,
    /// Horizontal blur (Java `blurX`).
    pub blur_x: f64,
    /// Vertical blur (Java `blurY`).
    pub blur_y: f64,
    /// Strength (Java `strength`).
    pub strength: f32,
    /// Inner glow flag (Java `innerGlow`).
    pub inner_glow: bool,
    /// Knockout flag (Java `knockout`).
    pub knockout: bool,
    /// Composite source flag (Java
    /// `compositeSource`, default true).
    pub composite_source: bool,
    /// Passes (Java `passes`, default 1).
    pub passes: i32,
}

impl GlowFilter {
    /// Filter id (Java `super(2)`).
    pub const ID: i32 = 2;

    /// Fresh filter (Java field initializer
    /// defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: FilterBase::new(Self::ID),
            glow_color: Rgba::new(255, 0, 0, 255),
            blur_x: 5.0,
            blur_y: 5.0,
            strength: 1.0,
            inner_glow: false,
            knockout: false,
            composite_source: true,
            passes: 1,
        }
    }
}

impl Default for GlowFilter {
    fn default() -> Self {
        Self::new()
    }
}

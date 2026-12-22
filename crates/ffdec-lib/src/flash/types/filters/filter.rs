// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.filters.FILTER`
//! (Java abstract class → enum over subclasses;
//! `apply`/`toSvg`/`getDeltaX/Y` image rendering
//! deferred, plus the static gradient-ratio
//! conversion helper).

use super::bevel_filter::BevelFilter;
use super::blur_filter::BlurFilter;
use super::color_matrix_filter::ColorMatrixFilter;
use super::convolution_filter::ConvolutionFilter;
use super::drop_shadow_filter::DropShadowFilter;
use super::glow_filter::GlowFilter;
use super::gradient_bevel_filter::GradientBevelFilter;
use super::gradient_glow_filter::GradientGlowFilter;
use std::f64::consts::PI;

/// Shared FILTER state (Java `FILTER.id` +
/// `@Internal enabled`, default true).
#[derive(Debug, Clone)]
pub struct FilterBase {
    /// Filter id (Java `id`).
    pub id: i32,
    /// Enabled flag (Java `enabled`, default true).
    pub enabled: bool,
}

impl FilterBase {
    /// Base state for a filter id (Java
    /// `FILTER(int)` constructor).
    #[must_use]
    pub const fn new(id: i32) -> Self {
        Self { id, enabled: true }
    }
}

/// Default angle (Java `45 * Math.PI / 180`).
#[must_use]
pub fn default_angle() -> f64 {
    45.0 * PI / 180.0
}

/// Filter (Java abstract `FILTER` → enum).
#[derive(Debug, Clone)]
pub enum Filter {
    /// Drop shadow filter (id 0).
    DropShadow(DropShadowFilter),
    /// Blur filter (id 1).
    Blur(BlurFilter),
    /// Glow filter (id 2).
    Glow(GlowFilter),
    /// Bevel filter (id 3).
    Bevel(BevelFilter),
    /// Gradient glow filter (id 4).
    GradientGlow(GradientGlowFilter),
    /// Convolution filter (id 5).
    Convolution(ConvolutionFilter),
    /// Color matrix filter (id 6).
    ColorMatrix(ColorMatrixFilter),
    /// Gradient bevel filter (id 7).
    GradientBevel(GradientBevelFilter),
}

impl Filter {
    /// Filter id (Java `FILTER.id`).
    #[must_use]
    pub fn id(&self) -> i32 {
        match self {
            Self::DropShadow(f) => f.base.id,
            Self::Blur(f) => f.base.id,
            Self::Glow(f) => f.base.id,
            Self::Bevel(f) => f.base.id,
            Self::GradientGlow(f) => f.base.id,
            Self::Convolution(f) => f.base.id,
            Self::ColorMatrix(f) => f.base.id,
            Self::GradientBevel(f) => f.base.id,
        }
    }

    /// Enabled flag (Java `FILTER.enabled`).
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        match self {
            Self::DropShadow(f) => f.base.enabled,
            Self::Blur(f) => f.base.enabled,
            Self::Glow(f) => f.base.enabled,
            Self::Bevel(f) => f.base.enabled,
            Self::GradientGlow(f) => f.base.enabled,
            Self::Convolution(f) => f.base.enabled,
            Self::ColorMatrix(f) => f.base.enabled,
            Self::GradientBevel(f) => f.base.enabled,
        }
    }
}

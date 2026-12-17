// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHFILLSTYLE`
//! (gradient payload as `MorphFillGradient` enum).

use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::morph_focal_gradient::MorphFocalGradient;
use super::morph_gradient::MorphGradient;

/// Morph fill gradient payload (Java `MORPHGRADIENT`
/// / `MORPHFOCALGRADIENT` union).
#[derive(Debug, Clone)]
pub enum MorphFillGradient {
    /// Plain morph gradient.
    Gradient(MorphGradient),
    /// Morph focal gradient.
    Focal(MorphFocalGradient),
}

/// Morph fill style (Java `MORPHFILLSTYLE`).
#[derive(Debug, Clone, Default)]
pub struct MorphFillStyle {
    /// Fill style type (Java `fillStyleType`).
    pub fill_style_type: i32,
    /// Start color (Java `startColor`).
    pub start_color: Option<Rgba>,
    /// End color (Java `endColor`).
    pub end_color: Option<Rgba>,
    /// Start gradient matrix (Java
    /// `startGradientMatrix`).
    pub start_gradient_matrix: Option<Matrix>,
    /// End gradient matrix (Java `endGradientMatrix`).
    pub end_gradient_matrix: Option<Matrix>,
    /// Gradient payload (Java `gradient`).
    pub gradient: Option<MorphFillGradient>,
    /// Bitmap character id (Java `bitmapId`).
    pub bitmap_id: i32,
    /// Start bitmap matrix (Java `startBitmapMatrix`).
    pub start_bitmap_matrix: Option<Matrix>,
    /// End bitmap matrix (Java `endBitmapMatrix`).
    pub end_bitmap_matrix: Option<Matrix>,
}

impl MorphFillStyle {
    /// Solid fill (Java `SOLID`).
    pub const SOLID: i32 = 0x00;
    /// Linear gradient (Java `LINEAR_GRADIENT`).
    pub const LINEAR_GRADIENT: i32 = 0x10;
    /// Radial gradient (Java `RADIAL_GRADIENT`).
    pub const RADIAL_GRADIENT: i32 = 0x12;
    /// Focal radial gradient (Java
    /// `FOCAL_RADIAL_GRADIENT`).
    pub const FOCAL_RADIAL_GRADIENT: i32 = 0x13;
    /// Repeating bitmap (Java `REPEATING_BITMAP`).
    pub const REPEATING_BITMAP: i32 = 0x40;
    /// Clipped bitmap (Java `CLIPPED_BITMAP`).
    pub const CLIPPED_BITMAP: i32 = 0x41;
    /// Non-smoothed repeating bitmap (Java
    /// `NON_SMOOTHED_REPEATING_BITMAP`).
    pub const NON_SMOOTHED_REPEATING_BITMAP: i32 = 0x42;
    /// Non-smoothed clipped bitmap (Java
    /// `NON_SMOOTHED_CLIPPED_BITMAP`).
    pub const NON_SMOOTHED_CLIPPED_BITMAP: i32 = 0x43;
}

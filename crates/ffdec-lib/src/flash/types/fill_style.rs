// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.FILLSTYLE`
//! (Java `color` is `RGB`; shape-3+ reads widen
//! to `RGBA` alpha 255 — documented).

use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::focal_gradient::FocalGradient;
use super::gradient::Gradient;

/// Fill gradient payload (Java `GRADIENT` /
/// `FOCALGRADIENT` union).
#[derive(Debug, Clone, PartialEq)]
pub enum FillGradient {
    /// Plain gradient (Java `GRADIENT`).
    Gradient(Gradient),
    /// Focal gradient (Java `FOCALGRADIENT`).
    Focal(FocalGradient),
}

/// Fill style (Java `FILLSTYLE`).
#[derive(Debug, Clone, Default)]
pub struct FillStyle {
    /// Fill style type (Java `fillStyleType`).
    pub fill_style_type: i32,
    /// RGBA-flag (Java `inShape3`).
    pub in_shape3: bool,
    /// Solid color (Java `color`; absent for
    /// non-solid types upstream).
    pub color: Option<Rgba>,
    /// Gradient matrix (Java `gradientMatrix`).
    pub gradient_matrix: Option<Matrix>,
    /// Gradient payload (Java `gradient`).
    pub gradient: Option<FillGradient>,
    /// Bitmap character id (Java `bitmapId`).
    pub bitmap_id: i32,
    /// Bitmap matrix (Java `bitmapMatrix`).
    pub bitmap_matrix: Option<Matrix>,
}

impl FillStyle {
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

impl PartialEq for FillStyle {
    fn eq(&self, other: &Self) -> bool {
        // Java FILLSTYLE.equals field list. The port stores
        // RGB colors widened to RGBA, so the Java RGB/RGBA
        // runtime-class distinction in color equality is
        // already flattened by the type port.
        self.fill_style_type == other.fill_style_type
            && self.in_shape3 == other.in_shape3
            && self.bitmap_id == other.bitmap_id
            && self.color == other.color
            && self.gradient_matrix == other.gradient_matrix
            && self.gradient == other.gradient
            && self.bitmap_matrix == other.bitmap_matrix
    }
}

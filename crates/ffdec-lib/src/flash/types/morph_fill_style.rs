// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHFILLSTYLE`
//! (gradient payload as `MorphFillGradient` enum).

use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::fill_style::{FillGradient, FillStyle};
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

    /// Morphs a matrix at a ratio (Java private
    /// `morphMatrix`, MORPHFILLSTYLE.java:178-196);
    /// a missing side yields no matrix, as upstream.
    fn morph_matrix(a: &Matrix, b: &Matrix, ratio: i32) -> Matrix {
        let ratio_d = f64::from(ratio) / 65535.0;
        let lerp_fixed = |start: i32, end: i32| -> f32 {
            Matrix::to_float(crate::flash::math::point2d::java_round_i32(
                f64::from(start) + f64::from(end - start) * ratio_d,
            ))
        };
        Matrix {
            scale_x: lerp_fixed(a.get_scale_x_integer(), b.get_scale_x_integer()),
            scale_y: lerp_fixed(a.get_scale_y_integer(), b.get_scale_y_integer()),
            rotate_skew0: lerp_fixed(a.get_rotate_skew0_integer(), b.get_rotate_skew0_integer()),
            rotate_skew1: lerp_fixed(a.get_rotate_skew1_integer(), b.get_rotate_skew1_integer()),
            translate_x: crate::flash::math::point2d::java_round_i32(
                f64::from(a.translate_x) + f64::from(b.translate_x - a.translate_x) * ratio_d,
            ),
            translate_y: crate::flash::math::point2d::java_round_i32(
                f64::from(a.translate_y) + f64::from(b.translate_y - a.translate_y) * ratio_d,
            ),
            has_rotate: true,
            has_scale: true,
            ..Matrix::default()
        }
    }

    /// Paired-matrix morph (Java null-side rule).
    fn morph_matrix_pair(
        start: Option<&Matrix>,
        end: Option<&Matrix>,
        ratio: i32,
    ) -> Option<Matrix> {
        match (start, end) {
            (Some(a), Some(b)) => Some(Self::morph_matrix(a, b, ratio)),
            _ => None,
        }
    }

    /// Fill style at a ratio (Java `getFillStyleAt`,
    /// MORPHFILLSTYLE.java:203-220). The Java color
    /// branch keys on `startColor` alone (the end
    /// color is its paired conditional); the port
    /// morphs when both sides are present.
    #[must_use]
    pub fn get_fill_style_at(&self, ratio: i32) -> FillStyle {
        let bitmap_matrix = if self.start_bitmap_matrix.is_some() {
            Self::morph_matrix_pair(
                self.start_bitmap_matrix.as_ref(),
                self.end_bitmap_matrix.as_ref(),
                ratio,
            )
        } else {
            None
        };
        let color = match (&self.start_color, &self.end_color) {
            (Some(start_color), Some(end_color)) => {
                Some(MorphGradient::morph_color(start_color, end_color, ratio))
            }
            _ => None,
        };
        let gradient = self.gradient.as_ref().map(|gradient| match gradient {
            MorphFillGradient::Gradient(morph) => {
                FillGradient::Gradient(morph.get_gradient_at(ratio))
            }
            MorphFillGradient::Focal(morph) => FillGradient::Focal(morph.get_gradient_at(ratio)),
        });
        let gradient_matrix = if self.start_gradient_matrix.is_some() {
            Self::morph_matrix_pair(
                self.start_gradient_matrix.as_ref(),
                self.end_gradient_matrix.as_ref(),
                ratio,
            )
        } else {
            None
        };
        FillStyle {
            fill_style_type: self.fill_style_type,
            bitmap_id: self.bitmap_id,
            bitmap_matrix,
            color,
            gradient,
            gradient_matrix,
            ..FillStyle::default()
        }
    }

    /// Start fill style (Java `getStartFillStyle`,
    /// MORPHFILLSTYLE.java:226-237).
    #[must_use]
    pub fn get_start_fill_style(&self) -> FillStyle {
        FillStyle {
            fill_style_type: self.fill_style_type,
            color: self.start_color,
            gradient_matrix: self.start_gradient_matrix.clone(),
            gradient: self.gradient.as_ref().map(|gradient| match gradient {
                MorphFillGradient::Gradient(morph) => {
                    FillGradient::Gradient(morph.get_start_gradient())
                }
                MorphFillGradient::Focal(morph) => FillGradient::Focal(morph.get_start_gradient()),
            }),
            bitmap_id: self.bitmap_id,
            bitmap_matrix: self.start_bitmap_matrix.clone(),
            ..FillStyle::default()
        }
    }

    /// End fill style (Java `getEndFillStyle`,
    /// MORPHFILLSTYLE.java:243-254).
    #[must_use]
    pub fn get_end_fill_style(&self) -> FillStyle {
        FillStyle {
            fill_style_type: self.fill_style_type,
            color: self.end_color,
            gradient_matrix: self.end_gradient_matrix.clone(),
            gradient: self.gradient.as_ref().map(|gradient| match gradient {
                MorphFillGradient::Gradient(morph) => {
                    FillGradient::Gradient(morph.get_end_gradient())
                }
                MorphFillGradient::Focal(morph) => FillGradient::Focal(morph.get_end_gradient()),
            }),
            bitmap_id: self.bitmap_id,
            bitmap_matrix: self.end_bitmap_matrix.clone(),
            ..FillStyle::default()
        }
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHFOCALGRADIENT`.

use super::focal_gradient::FocalGradient;
use super::morph_grad_record::MorphGradRecord;
use super::morph_gradient::MorphGradient;

/// Morph focal gradient (Java `MORPHFOCALGRADIENT`).
#[derive(Debug, Clone, Default)]
pub struct MorphFocalGradient {
    /// Spread mode (Java `spreadMode`).
    pub spread_mode: i32,
    /// Interpolation mode (Java `interpolationMode`).
    pub interpolation_mode: i32,
    /// Gradient records (Java `gradientRecords`).
    pub gradient_records: Vec<MorphGradRecord>,
    /// Start focal point (Java `startFocalPoint`).
    pub start_focal_point: f32,
    /// End focal point (Java `endFocalPoint`).
    pub end_focal_point: f32,
}

impl MorphFocalGradient {
    /// Focal gradient at a ratio (Java
    /// `getGradientAt`, MORPHFOCALGRADIENT.java:72-86).
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "Java float arithmetic converts the int ratio the same way"
    )]
    pub fn get_gradient_at(&self, ratio: i32) -> FocalGradient {
        FocalGradient {
            spread_mode: self.spread_mode,
            interpolation_mode: self.interpolation_mode,
            gradient_records: self
                .gradient_records
                .iter()
                .map(|record| super::grad_record::GradRecord {
                    ratio: record.start_ratio
                        + (record.end_ratio - record.start_ratio) * ratio / 65535,
                    in_shape3: false,
                    color: MorphGradient::morph_color(
                        &record.start_color,
                        &record.end_color,
                        ratio,
                    ),
                })
                .collect(),
            focal_point: self.start_focal_point
                + (self.end_focal_point - self.start_focal_point) * ratio as f32 / 65535.0,
        }
    }

    /// Start focal gradient (Java `getStartGradient`,
    /// MORPHFOCALGRADIENT.java:57-69).
    #[must_use]
    pub fn get_start_gradient(&self) -> FocalGradient {
        FocalGradient {
            spread_mode: self.spread_mode,
            interpolation_mode: self.interpolation_mode,
            gradient_records: self
                .gradient_records
                .iter()
                .map(MorphGradRecord::get_start_record)
                .collect(),
            focal_point: self.start_focal_point,
        }
    }

    /// End focal gradient (Java `getEndGradient`,
    /// MORPHFOCALGRADIENT.java:42-54).
    #[must_use]
    pub fn get_end_gradient(&self) -> FocalGradient {
        FocalGradient {
            spread_mode: self.spread_mode,
            interpolation_mode: self.interpolation_mode,
            gradient_records: self
                .gradient_records
                .iter()
                .map(MorphGradRecord::get_end_record)
                .collect(),
            focal_point: self.end_focal_point,
        }
    }
}

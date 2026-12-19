// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHGRADIENT`.

use crate::flash::types::rgba::Rgba;

use super::gradient::Gradient;
use super::morph_grad_record::MorphGradRecord;

/// Morph gradient (Java `MORPHGRADIENT`).
#[derive(Debug, Clone, Default)]
pub struct MorphGradient {
    /// Spread mode (Java `spreadMode`).
    pub spread_mode: i32,
    /// Interpolation mode (Java `interpolationMode`).
    pub interpolation_mode: i32,
    /// Gradient records (Java `gradientRecords`).
    pub gradient_records: Vec<MorphGradRecord>,
}

impl MorphGradient {
    /// Morphs a color at a ratio (Java static
    /// `morphColor`, MORPHGRADIENT.java:60-78):
    /// per-channel lerp in double (alpha in float
    /// upstream), truncated, clamped to 255 above.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "Java (int) casts of the lerped channel doubles mirror the port conversion"
    )]
    pub fn morph_color(c1: &Rgba, c2: &Rgba, ratio: i32) -> Rgba {
        fn clamp_channel(value: i32) -> i32 {
            if value > 255 { 255 } else { value }
        }
        let ratio_d = f64::from(ratio);
        let red = clamp_channel(
            (f64::from(c1.red) + f64::from(c2.red - c1.red) * ratio_d / 65535.0 + 0.5) as i32,
        );
        let green = clamp_channel(
            (f64::from(c1.green) + f64::from(c2.green - c1.green) * ratio_d / 65535.0 + 0.5) as i32,
        );
        let blue = clamp_channel(
            (f64::from(c1.blue) + f64::from(c2.blue - c1.blue) * ratio_d / 65535.0 + 0.5) as i32,
        );
        // Java alpha uses float division (65535.0f).
        let alpha_f =
            c1.alpha as f32 + ((c2.alpha - c1.alpha) as f32 * ratio as f32) / 65535.0 + 0.5;
        let alpha = clamp_channel(alpha_f as i32);
        Rgba::new(red, green, blue, alpha)
    }

    /// Gradient at a ratio (Java `getGradientAt`,
    /// MORPHGRADIENT.java:86-99).
    #[must_use]
    pub fn get_gradient_at(&self, ratio: i32) -> Gradient {
        Gradient {
            spread_mode: self.spread_mode,
            interpolation_mode: self.interpolation_mode,
            gradient_records: self
                .gradient_records
                .iter()
                .map(|record| super::grad_record::GradRecord {
                    ratio: record.start_ratio
                        + (record.end_ratio - record.start_ratio) * ratio / 65535,
                    in_shape3: false,
                    color: Self::morph_color(&record.start_color, &record.end_color, ratio),
                })
                .collect(),
        }
    }

    /// Start gradient (Java `getStartGradient`,
    /// MORPHGRADIENT.java:106-115).
    #[must_use]
    pub fn get_start_gradient(&self) -> Gradient {
        Gradient {
            spread_mode: self.spread_mode,
            interpolation_mode: self.interpolation_mode,
            gradient_records: self
                .gradient_records
                .iter()
                .map(MorphGradRecord::get_start_record)
                .collect(),
        }
    }

    /// End gradient (Java `getEndGradient`,
    /// MORPHGRADIENT.java:122-131).
    #[must_use]
    pub fn get_end_gradient(&self) -> Gradient {
        Gradient {
            spread_mode: self.spread_mode,
            interpolation_mode: self.interpolation_mode,
            gradient_records: self
                .gradient_records
                .iter()
                .map(MorphGradRecord::get_end_record)
                .collect(),
        }
    }
}

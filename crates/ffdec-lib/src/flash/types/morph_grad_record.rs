// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHGRADRECORD`.

use crate::flash::types::rgba::Rgba;

/// Morph gradient record (Java `MORPHGRADRECORD`).
#[derive(Debug, Clone, Default)]
pub struct MorphGradRecord {
    /// Start ratio (Java `startRatio`).
    pub start_ratio: i32,
    /// Start color (Java `startColor`).
    pub start_color: Rgba,
    /// End ratio (Java `endRatio`).
    pub end_ratio: i32,
    /// End color (Java `endColor`).
    pub end_color: Rgba,
}

impl MorphGradRecord {
    /// Start record (Java `getStartRecord`,
    /// MORPHGRADRECORD.java:55-60).
    #[must_use]
    pub fn get_start_record(&self) -> super::grad_record::GradRecord {
        super::grad_record::GradRecord {
            ratio: self.start_ratio,
            in_shape3: false,
            color: self.start_color,
        }
    }

    /// End record (Java `getEndRecord`,
    /// MORPHGRADRECORD.java:66-71).
    #[must_use]
    pub fn get_end_record(&self) -> super::grad_record::GradRecord {
        super::grad_record::GradRecord {
            ratio: self.end_ratio,
            in_shape3: false,
            color: self.end_color,
        }
    }
}

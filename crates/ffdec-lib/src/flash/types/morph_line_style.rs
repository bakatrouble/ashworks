// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHLINESTYLE`.

use crate::flash::types::rgba::Rgba;

use super::line_style::LineStyle;
use super::morph_gradient::MorphGradient;

/// Morph line style (Java `MORPHLINESTYLE`).
#[derive(Debug, Clone, Default)]
pub struct MorphLineStyle {
    /// Start width (Java `startWidth`).
    pub start_width: i32,
    /// End width (Java `endWidth`).
    pub end_width: i32,
    /// Start color (Java `startColor`).
    pub start_color: Rgba,
    /// End color (Java `endColor`).
    pub end_color: Rgba,
}

impl MorphLineStyle {
    /// Start line style (Java `getStartLineStyle`,
    /// MORPHLINESTYLE.java:55-60).
    #[must_use]
    pub fn get_start_line_style(&self) -> LineStyle {
        LineStyle {
            color: Some(self.start_color),
            width: self.start_width,
        }
    }

    /// Line style at a ratio (Java `getLineStyleAt`,
    /// MORPHLINESTYLE.java:67-72; width lerp is Java
    /// int arithmetic).
    #[must_use]
    pub fn get_line_style_at(&self, ratio: i32) -> LineStyle {
        LineStyle {
            color: Some(MorphGradient::morph_color(
                &self.start_color,
                &self.end_color,
                ratio,
            )),
            width: self.start_width + (self.end_width - self.start_width) * ratio / 65535,
        }
    }

    /// End line style (Java `getEndLineStyle`,
    /// MORPHLINESTYLE.java:78-83).
    #[must_use]
    pub fn get_end_line_style(&self) -> LineStyle {
        LineStyle {
            color: Some(self.end_color),
            width: self.end_width,
        }
    }
}

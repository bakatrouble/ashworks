// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHFILLSTYLEARRAY`.

use super::fill_style_array::FillStyleArray;
use super::morph_fill_style::MorphFillStyle;

/// Morph fill style array (Java `MORPHFILLSTYLEARRAY`).
#[derive(Debug, Clone, Default)]
pub struct MorphFillStyleArray {
    /// Fill styles (Java `fillStyles`).
    pub fill_styles: Vec<MorphFillStyle>,
}

impl MorphFillStyleArray {
    /// Fill styles at a ratio (Java `getFillStylesAt`,
    /// MORPHFILLSTYLEARRAY.java:66-73).
    #[must_use]
    pub fn get_fill_styles_at(&self, ratio: i32) -> FillStyleArray {
        FillStyleArray {
            fill_styles: self
                .fill_styles
                .iter()
                .map(|style| style.get_fill_style_at(ratio))
                .collect(),
        }
    }

    /// Start fill styles (Java `getStartFillStyles`,
    /// MORPHFILLSTYLEARRAY.java:79-86).
    #[must_use]
    pub fn get_start_fill_styles(&self) -> FillStyleArray {
        FillStyleArray {
            fill_styles: self
                .fill_styles
                .iter()
                .map(MorphFillStyle::get_start_fill_style)
                .collect(),
        }
    }

    /// End fill styles (Java `getEndFillStyles`,
    /// MORPHFILLSTYLEARRAY.java:92-99).
    #[must_use]
    pub fn get_end_fill_styles(&self) -> FillStyleArray {
        FillStyleArray {
            fill_styles: self
                .fill_styles
                .iter()
                .map(MorphFillStyle::get_end_fill_style)
                .collect(),
        }
    }
}

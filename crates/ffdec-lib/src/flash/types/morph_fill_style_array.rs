// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHFILLSTYLEARRAY`.

use super::morph_fill_style::MorphFillStyle;

/// Morph fill style array (Java `MORPHFILLSTYLEARRAY`).
#[derive(Debug, Clone, Default)]
pub struct MorphFillStyleArray {
    /// Fill styles (Java `fillStyles`).
    pub fill_styles: Vec<MorphFillStyle>,
}

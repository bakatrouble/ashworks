// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.FILLSTYLEARRAY`.

use super::fill_style::FillStyle;

/// Fill style array (Java `FILLSTYLEARRAY`).
#[derive(Debug, Clone, Default)]
pub struct FillStyleArray {
    /// Fill styles (Java `fillStyles`).
    pub fill_styles: Vec<FillStyle>,
}

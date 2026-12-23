// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.LINESTYLEARRAY`
//! (Java holds one of the two arrays; the port
//! uses an enum over them).

use super::line_style::LineStyle;
use super::line_style2::LineStyle2;

/// Line style array (Java `LINESTYLEARRAY`).
#[derive(Debug, Clone)]
pub enum LineStyleArray {
    /// V1 styles (Java `lineStyles`, shapeNum <= 3).
    V1(Vec<LineStyle>),
    /// V2 styles (Java `lineStyles2`, shapeNum > 3).
    V2(Vec<LineStyle2>),
}

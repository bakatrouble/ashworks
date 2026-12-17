// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHLINESTYLEARRAY`
//! (Java holds one of the two arrays; port uses
//! an enum).

use super::morph_line_style::MorphLineStyle;
use super::morph_line_style2::MorphLineStyle2;

/// Morph line style array (Java `MORPHLINESTYLEARRAY`).
#[derive(Debug, Clone)]
pub enum MorphLineStyleArray {
    /// V1 styles (Java `lineStyles`, morphShapeNum 1).
    V1(Vec<MorphLineStyle>),
    /// V2 styles (Java `lineStyles2`, morphShapeNum 2).
    V2(Vec<MorphLineStyle2>),
}

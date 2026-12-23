// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.MORPHLINESTYLEARRAY`
//! (Java holds one of the two arrays; port uses
//! an enum).

use super::line_style_array::LineStyleArray;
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

impl MorphLineStyleArray {
    /// Line styles at a ratio (Java `getLineStylesAt`,
    /// MORPHLINESTYLEARRAY.java:49-64). A shapeNum /
    /// variant mismatch yields an empty V1 array
    /// (Java leaves both arrays null there).
    #[must_use]
    pub fn get_line_styles_at(&self, shape_num: i32, ratio: i32) -> LineStyleArray {
        match (shape_num, self) {
            (1, Self::V1(styles)) => {
                LineStyleArray::V1(styles.iter().map(|s| s.get_line_style_at(ratio)).collect())
            }
            (2, Self::V2(styles)) => {
                LineStyleArray::V2(styles.iter().map(|s| s.get_line_style2_at(ratio)).collect())
            }
            _ => LineStyleArray::V1(Vec::new()),
        }
    }

    /// Start line styles (Java `getStartLineStyles`,
    /// MORPHLINESTYLEARRAY.java:71-86).
    #[must_use]
    pub fn get_start_line_styles(&self, shape_num: i32) -> LineStyleArray {
        match (shape_num, self) {
            (1, Self::V1(styles)) => LineStyleArray::V1(
                styles
                    .iter()
                    .map(MorphLineStyle::get_start_line_style)
                    .collect(),
            ),
            (2, Self::V2(styles)) => LineStyleArray::V2(
                styles
                    .iter()
                    .map(MorphLineStyle2::get_start_line_style2)
                    .collect(),
            ),
            _ => LineStyleArray::V1(Vec::new()),
        }
    }

    /// End line styles (Java `getEndLineStyles`,
    /// MORPHLINESTYLEARRAY.java:93-108).
    #[must_use]
    pub fn get_end_line_styles(&self, shape_num: i32) -> LineStyleArray {
        match (shape_num, self) {
            (1, Self::V1(styles)) => LineStyleArray::V1(
                styles
                    .iter()
                    .map(MorphLineStyle::get_end_line_style)
                    .collect(),
            ),
            (2, Self::V2(styles)) => LineStyleArray::V2(
                styles
                    .iter()
                    .map(MorphLineStyle2::get_end_line_style2)
                    .collect(),
            ),
            _ => LineStyleArray::V1(Vec::new()),
        }
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.types.SHAPEWITHSTYLE`
//! (extends `SHAPE`: bit counts + records).

use super::fill_style_array::FillStyleArray;
use super::line_style_array::LineStyleArray;
use super::shaperecords::shape_record::ShapeRecord;

/// Shape with style arrays (Java `SHAPEWITHSTYLE`).
#[derive(Debug, Clone)]
pub struct ShapeWithStyle {
    /// Fill styles (Java `fillStyles`).
    pub fill_styles: FillStyleArray,
    /// Line styles (Java `lineStyles`).
    pub line_styles: LineStyleArray,
    /// Fill bit count (Java `numFillBits`).
    pub num_fill_bits: i32,
    /// Line bit count (Java `numLineBits`).
    pub num_line_bits: i32,
    /// Shape records (Java `shapeRecords`).
    pub shape_records: Vec<ShapeRecord>,
}

impl Default for ShapeWithStyle {
    fn default() -> Self {
        Self {
            fill_styles: FillStyleArray::default(),
            line_styles: LineStyleArray::V1(Vec::new()),
            num_fill_bits: 0,
            num_line_bits: 0,
            shape_records: Vec::new(),
        }
    }
}

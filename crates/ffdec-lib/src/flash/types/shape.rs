// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.SHAPE`.
//! Bounds/stroke-width helpers landed FLEX-218
//! tags2 slice 9; the outline rendering helpers
//! (`getOutline` AWT, `resize`) remain deferred
//! with `SHAPERECORD` (FLEX-225).

use super::line_style_array::LineStyleArray;
use super::rect::Rect;
use super::shaperecords::shape_record::ShapeRecord;

/// Shape (Java `SHAPE`).
#[derive(Debug, Clone, Default)]
pub struct Shape {
    /// Fill bit count (Java `numFillBits`).
    pub num_fill_bits: i32,
    /// Line bit count (Java `numLineBits`).
    pub num_line_bits: i32,
    /// Shape records (Java `shapeRecords`).
    pub shape_records: Vec<ShapeRecord>,
}

impl Shape {
    /// Bounds of the shape (Java `getBounds`,
    /// SHAPE.java:101-108: empty base line styles).
    #[must_use]
    pub fn get_bounds(&self, shape_num: i32) -> Rect {
        ShapeRecord::get_bounds(
            &self.shape_records,
            &LineStyleArray::V1(Vec::new()),
            shape_num,
            false,
        )
    }

    /// Edge bounds (Java `getEdgeBounds`,
    /// SHAPE.java:112-114: shapeNum 1, edge mode).
    #[must_use]
    pub fn get_edge_bounds(&self) -> Rect {
        ShapeRecord::get_bounds(
            &self.shape_records,
            &LineStyleArray::V1(Vec::new()),
            1,
            true,
        )
    }

    /// Maximum stroke width (Java
    /// `getMaxStrokeWidth`, SHAPE.java:210-212).
    #[must_use]
    pub fn get_max_stroke_width(&self, shape_num: i32) -> i32 {
        ShapeRecord::get_max_stroke_width(&self.shape_records, None, shape_num)
    }
}

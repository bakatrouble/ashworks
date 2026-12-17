// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.SHAPE`
//! (bit counts + records; Java rendering helpers
//! deferred with `SHAPERECORD`).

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

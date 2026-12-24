// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (parse + `toSHAPE` + records constructor)
//! of
//! `com.jpexs.decompiler.flash.types.gfx.GlyphType`
//! (`write` landed with the GFx tag writers).

use crate::end_of_stream_exception::EndOfStreamException;
use crate::types::line_style_array::LineStyleArray;
use crate::types::shape::Shape;
use crate::types::shaperecords::end_shape_record::EndShapeRecord;
use crate::types::shaperecords::shape_record::ShapeRecord;
use crate::types::shaperecords::style_change_record::StyleChangeRecord;

use super::contour_type::ContourType;
use super::gfx_input_stream::GFxInputStream;

/// One GFx glyph (Java `GlyphType`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphType {
    /// Bounding box [xmin, ymin, xmax, ymax]
    /// (Java `boundingBox`).
    pub bounding_box: [i32; 4],
    /// Contours (Java `contours`).
    pub contours: Vec<ContourType>,
}

impl Default for GlyphType {
    fn default() -> Self {
        Self {
            bounding_box: [0, 0, 1, 1],
            contours: Vec::new(),
        }
    }
}

impl GlyphType {
    /// Constructs from shape records (Java
    /// `(List<SHAPERECORD>)` constructor): bounds
    /// from `SHAPERECORD.getBounds`, contours split
    /// at move-to style changes.
    #[must_use]
    pub fn from_records(records: Vec<ShapeRecord>) -> Self {
        let bounds = ShapeRecord::get_bounds(&records, &LineStyleArray::V1(Vec::new()), 1, false);
        let mut contours: Vec<ContourType> = Vec::new();
        let mut cont: Vec<ShapeRecord> = Vec::new();
        for record in records {
            if matches!(&record, ShapeRecord::StyleChange(style) if style.state_move_to)
                && !cont.is_empty()
            {
                contours.push(ContourType::from_records(&cont));
                cont.clear();
            }
            cont.push(record);
        }
        if !cont.is_empty() {
            contours.push(ContourType::from_records(&cont));
        }
        Self {
            bounding_box: [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max],
            contours,
        }
    }

    /// Constructs from stream (Java `(sis,
    /// fontOffset)` constructor).
    pub fn from_data(
        sis: &mut GFxInputStream,
        font_offset: i64,
    ) -> Result<Self, EndOfStreamException> {
        let mut bounding_box = [0_i32; 4];
        for entry in &mut bounding_box {
            *entry = sis.read_si15()?;
        }
        let num_contours = sis.read_ui15()?;
        let num_contours = usize::try_from(num_contours).unwrap_or(0);
        let mut contours: Vec<ContourType> =
            Vec::with_capacity(num_contours.min(usize::try_from(sis.available()).unwrap_or(0)));
        for _ in 0..num_contours {
            contours.push(ContourType::from_data(sis, font_offset)?);
        }
        Ok(Self {
            bounding_box,
            contours,
        })
    }

    /// Converts to a SWF shape (Java `toSHAPE`).
    #[must_use]
    pub fn to_shape(&self) -> Shape {
        let mut records: Vec<ShapeRecord> = Vec::new();
        records.push(ShapeRecord::StyleChange(StyleChangeRecord {
            fill_style0: 0,
            fill_style1: 1,
            state_fill_style1: true,
            ..StyleChangeRecord::default()
        }));
        for contour in &self.contours {
            records.extend(contour.to_shape_records());
        }
        records.push(ShapeRecord::End(EndShapeRecord::default()));
        Shape {
            num_fill_bits: 1,
            num_line_bits: 0,
            shape_records: records,
        }
    }
}

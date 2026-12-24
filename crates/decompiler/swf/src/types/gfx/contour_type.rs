// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (parse + records conversion) of
//! `com.jpexs.decompiler.flash.types.gfx.ContourType`
//! (`write` deferred with GFx serialization).
//! Documented deviation: Java `calculateBits()`
//! on the generated `StyleChangeRecord` is not
//! ported (no port-side counterpart); the
//! closing-edge `simplify`/`calculateBits` are.

use crate::end_of_stream_exception::EndOfStreamException;
use crate::types::shaperecords::shape_record::ShapeRecord;
use crate::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use crate::types::shaperecords::style_change_record::StyleChangeRecord;

use super::edge_type::EdgeType;
use super::gfx_input_stream::GFxInputStream;

/// One glyph contour (Java `ContourType`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContourType {
    /// Move-to X (Java `moveToX`).
    pub move_to_x: i32,
    /// Move-to Y (Java `moveToY`).
    pub move_to_y: i32,
    /// Edges (Java `edges`).
    pub edges: Vec<EdgeType>,
    /// Reference contour flag (Java
    /// `isReference`).
    pub is_reference: bool,
    /// Reference offset (Java `reference`;
    /// not populated by the stream constructor
    /// upstream).
    pub reference: i64,
}

impl ContourType {
    /// Constructs from shape records (Java
    /// `(List<SHAPERECORD>)` constructor; the
    /// upstream `divider` is always 1).
    #[must_use]
    pub fn from_records(records: &[ShapeRecord]) -> Self {
        let mut contour = Self::default();
        let mut index = 0_usize;
        for record in records {
            index += 1;
            if let ShapeRecord::StyleChange(style) = record
                && style.state_move_to
            {
                contour.move_to_x = style.move_delta_x;
                contour.move_to_y = style.move_delta_y;
                break;
            }
        }
        // Java loop starts after the move record
        // (or at 0 when no move was found, its
        // closed-form counter having advanced
        // past the last examined record).
        let mut edges: Vec<EdgeType> = Vec::new();
        for record in records.iter().skip(index) {
            match record {
                ShapeRecord::Straight(straight) => {
                    if straight.general_line_flag {
                        edges.push(EdgeType::new_line(straight.delta_x, straight.delta_y));
                    } else if straight.vert_line_flag {
                        edges.push(EdgeType::new_axis(true, straight.delta_y));
                    } else {
                        edges.push(EdgeType::new_axis(false, straight.delta_x));
                    }
                }
                ShapeRecord::Curved(curved) => {
                    edges.push(EdgeType::new_quad(
                        curved.control_delta_x,
                        curved.control_delta_y,
                        curved.anchor_delta_x,
                        curved.anchor_delta_y,
                    ));
                }
                _ => {}
            }
        }
        contour.edges = edges;
        contour
    }

    /// Constructs from stream (Java `(sis,
    /// fontOffset)` constructor; reference
    /// contours read their edges at
    /// `font_offset + reference`).
    pub fn from_data(
        sis: &mut GFxInputStream,
        font_offset: i64,
    ) -> Result<Self, EndOfStreamException> {
        let move_to_x = sis.read_si15()?;
        let move_to_y = sis.read_si15()?;
        let mut num_edges_ref = sis.read_ui30()?;
        let is_reference = num_edges_ref & 1 == 1;
        num_edges_ref >>= 1;
        let old_pos = sis.get_pos();
        let num_edges: usize = if is_reference {
            sis.set_pos(font_offset + num_edges_ref);
            usize::try_from(sis.read_ui30()? >> 1).unwrap_or(0)
        } else {
            usize::try_from(num_edges_ref).unwrap_or(0)
        };
        let mut edges: Vec<EdgeType> =
            Vec::with_capacity(num_edges.min(usize::try_from(sis.available()).unwrap_or(0)));
        for _ in 0..num_edges {
            edges.push(EdgeType::from_data(sis)?);
        }
        if is_reference {
            sis.set_pos(old_pos);
        }
        Ok(Self {
            move_to_x,
            move_to_y,
            edges,
            is_reference,
            reference: 0,
        })
    }

    /// Converts to SWF shape records (Java
    /// `toSHAPERECORDS`; unknown edge kinds are
    /// skipped where Java would add `null`).
    #[must_use]
    pub fn to_shape_records(&self) -> Vec<ShapeRecord> {
        let mut records: Vec<ShapeRecord> = Vec::new();
        let style = StyleChangeRecord {
            state_move_to: true,
            move_delta_x: self.move_to_x,
            move_delta_y: self.move_to_y,
            ..StyleChangeRecord::default()
        };
        records.push(ShapeRecord::StyleChange(style));
        for edge in &self.edges {
            if let Some(record) = edge.to_shape_record() {
                records.push(record);
            }
        }
        let mut x = self.move_to_x;
        let mut y = self.move_to_y;
        for record in &records {
            x = record.change_x(x);
            y = record.change_y(y);
        }
        let mut close = StraightEdgeRecord {
            general_line_flag: true,
            delta_x: self.move_to_x - x,
            delta_y: self.move_to_y - y,
            ..StraightEdgeRecord::default()
        };
        close.simplify();
        close.calculate_bits();
        records.push(ShapeRecord::Straight(close));
        records
    }
}

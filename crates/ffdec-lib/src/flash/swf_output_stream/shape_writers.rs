// SPDX-License-Identifier: LGPL-3.0-or-later
//! SHAPE/SHAPEWITHSTYLE/SHAPERECORDS writers of
//! `SWFOutputStream` (Java lines 1589-1752).
//! Java mutates the shape/record bit-count fields
//! while writing (`calculateSHAPEFillLineBits`,
//! `cer.numBits`, `scr.moveBits`); the port
//! recomputes the same counts locally and leaves
//! the stored fields untouched (documented
//! deviation; `_debugCopy` maxima omitted).

use crate::flash::types::shape::Shape;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;

use super::{SwfOutputResult, SwfOutputStream};

/// Java `calculateSHAPEFillLineBits` (line 1601)
/// over a record list: returns (fillBits, lineBits).
fn calculate_fill_line_bits(records: &[ShapeRecord]) -> (i32, i32) {
    let mut num_fill_bits = 0;
    let mut num_line_bits = 0;
    for record in records {
        if let ShapeRecord::StyleChange(scr) = record {
            if scr.state_fill_style0 {
                num_fill_bits =
                    num_fill_bits.max(SwfOutputStream::get_needed_bits_u_single(scr.fill_style0));
            }
            if scr.state_fill_style1 {
                num_fill_bits =
                    num_fill_bits.max(SwfOutputStream::get_needed_bits_u_single(scr.fill_style1));
            }
            if scr.state_line_style {
                num_line_bits =
                    num_line_bits.max(SwfOutputStream::get_needed_bits_u_single(scr.line_style));
            }
            if scr.state_new_styles {
                break;
            }
        }
    }
    (num_fill_bits, num_line_bits)
}

impl SwfOutputStream {
    /// Writes SHAPE (Java `writeSHAPE`, line 1589).
    pub fn write_shape(&mut self, value: &Shape, shape_num: i32) -> SwfOutputResult<()> {
        let (num_fill_bits, num_line_bits) = calculate_fill_line_bits(&value.shape_records);
        self.write_ub(4, i64::from(num_fill_bits))?;
        self.write_ub(4, i64::from(num_line_bits))?;
        self.write_shape_records(
            &value.shape_records,
            num_fill_bits,
            num_line_bits,
            shape_num,
        )
    }

    /// Writes SHAPEWITHSTYLE (Java
    /// `writeSHAPEWITHSTYLE`, line 1638).
    pub fn write_shape_with_style(
        &mut self,
        value: &ShapeWithStyle,
        shape_num: i32,
    ) -> SwfOutputResult<()> {
        self.write_fill_style_array(&value.fill_styles, shape_num)?;
        self.write_line_style_array(&value.line_styles, shape_num)?;
        let (num_fill_bits, num_line_bits) = calculate_fill_line_bits(&value.shape_records);
        self.write_ub(4, i64::from(num_fill_bits))?;
        self.write_ub(4, i64::from(num_line_bits))?;
        self.write_shape_records(
            &value.shape_records,
            num_fill_bits,
            num_line_bits,
            shape_num,
        )
    }

    /// Writes SHAPERECORDs (Java private
    /// `writeSHAPERECORDS`, line 1656).
    pub fn write_shape_records(
        &mut self,
        value: &[ShapeRecord],
        fill_bits: i32,
        line_bits: i32,
        shape_num: i32,
    ) -> SwfOutputResult<()> {
        let mut fill_bits = fill_bits;
        let mut line_bits = line_bits;
        for record in value {
            match record {
                ShapeRecord::Curved(cer) => {
                    self.write_ub(1, 1)?;
                    self.write_ub(1, 0)?;
                    self.write_curved_edge(cer)?;
                }
                ShapeRecord::Straight(ser) => {
                    self.write_ub(1, 1)?;
                    self.write_ub(1, 1)?;
                    self.write_straight_edge(ser)?;
                }
                ShapeRecord::StyleChange(scr) => {
                    self.write_ub(1, 0)?;
                    self.write_ub(1, i32::from(scr.state_new_styles).into())?;
                    self.write_ub(1, i32::from(scr.state_line_style).into())?;
                    self.write_ub(1, i32::from(scr.state_fill_style1).into())?;
                    self.write_ub(1, i32::from(scr.state_fill_style0).into())?;
                    self.write_ub(1, i32::from(scr.state_move_to).into())?;
                    if scr.state_move_to {
                        let move_bits =
                            Self::get_needed_bits_s(&[scr.move_delta_x, scr.move_delta_y]);
                        self.write_ub(5, i64::from(move_bits))?;
                        self.write_sb(move_bits, i64::from(scr.move_delta_x))?;
                        self.write_sb(move_bits, i64::from(scr.move_delta_y))?;
                    }
                    if scr.state_fill_style0 {
                        self.write_ub(fill_bits, i64::from(scr.fill_style0))?;
                    }
                    if scr.state_fill_style1 {
                        self.write_ub(fill_bits, i64::from(scr.fill_style1))?;
                    }
                    if scr.state_line_style {
                        self.write_ub(line_bits, i64::from(scr.line_style))?;
                    }
                    if scr.state_new_styles {
                        let empty_fill =
                            crate::flash::types::fill_style_array::FillStyleArray::default();
                        let empty_line =
                            crate::flash::types::line_style_array::LineStyleArray::V1(Vec::new());
                        let fill_styles = scr.fill_styles.as_ref().unwrap_or(&empty_fill);
                        let line_styles = scr.line_styles.as_ref().unwrap_or(&empty_line);
                        self.write_fill_style_array(fill_styles, shape_num)?;
                        self.write_line_style_array(line_styles, shape_num)?;
                        fill_bits = Self::get_needed_bits_u_single(
                            i32::try_from(fill_styles.fill_styles.len()).unwrap_or(i32::MAX),
                        );
                        let line_count = match (shape_num <= 3, line_styles) {
                            (
                                true,
                                crate::flash::types::line_style_array::LineStyleArray::V1(styles),
                            ) => styles.len(),
                            (
                                false,
                                crate::flash::types::line_style_array::LineStyleArray::V2(styles),
                            ) => styles.len(),
                            _ => 0,
                        };
                        line_bits = Self::get_needed_bits_u_single(
                            i32::try_from(line_count).unwrap_or(i32::MAX),
                        );
                        self.write_ub(4, i64::from(fill_bits))?;
                        self.write_ub(4, i64::from(line_bits))?;
                    }
                }
                ShapeRecord::End(_end) => {
                    self.write_ub(1, 0)?;
                    self.write_ub(5, 0)?;
                }
            }
        }
        self.align_byte();
        Ok(())
    }

    fn write_curved_edge(&mut self, cer: &CurvedEdgeRecord) -> SwfOutputResult<()> {
        // Java lines 1661-1672 (numBits recomputed).
        let num_bits = (Self::get_needed_bits_s(&[
            cer.control_delta_x,
            cer.control_delta_y,
            cer.anchor_delta_x,
            cer.anchor_delta_y,
        ]) - 2)
            .max(0);
        self.write_ub(4, i64::from(num_bits))?;
        self.write_sb(num_bits + 2, i64::from(cer.control_delta_x))?;
        self.write_sb(num_bits + 2, i64::from(cer.control_delta_y))?;
        self.write_sb(num_bits + 2, i64::from(cer.anchor_delta_x))?;
        self.write_sb(num_bits + 2, i64::from(cer.anchor_delta_y))
    }

    fn write_straight_edge(&mut self, ser: &StraightEdgeRecord) -> SwfOutputResult<()> {
        // Java lines 1674-1695 (numBits recomputed).
        let num_bits = (Self::get_needed_bits_s(&[ser.delta_x, ser.delta_y]) - 2).max(0);
        self.write_ub(4, i64::from(num_bits))?;
        self.write_ub(1, i32::from(ser.general_line_flag).into())?;
        if !ser.general_line_flag {
            self.write_ub(1, i32::from(ser.vert_line_flag).into())?;
        }
        if ser.general_line_flag || !ser.vert_line_flag {
            self.write_sb(num_bits + 2, i64::from(ser.delta_x))?;
        }
        if ser.general_line_flag || ser.vert_line_flag {
            self.write_sb(num_bits + 2, i64::from(ser.delta_y))?;
        }
        Ok(())
    }
}

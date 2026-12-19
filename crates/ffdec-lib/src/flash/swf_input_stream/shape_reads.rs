// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shape readers of `SWFInputStream` (layout
//! split): GRADRECORD/GRADIENT/FOCALGRADIENT,
//! FILLSTYLE(+ARRAY), LINESTYLE/LINESTYLE2(+ARRAY),
//! SHAPERECORD(S) and SHAPEWITHSTYLE — ported
//! statement-for-statement. RGB colors widen to
//! RGBA (alpha 255), as in the type docs.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::fill_style::{FillGradient, FillStyle};
use crate::flash::types::fill_style_array::FillStyleArray;
use crate::flash::types::focal_gradient::FocalGradient;
use crate::flash::types::grad_record::GradRecord;
use crate::flash::types::gradient::Gradient;
use crate::flash::types::kerning_record::KerningRecord;
use crate::flash::types::line_style::LineStyle;
use crate::flash::types::line_style_array::LineStyleArray;
use crate::flash::types::line_style2::LineStyle2;
use crate::flash::types::rgba::Rgba;
use crate::flash::types::shape_with_style::ShapeWithStyle;
use crate::flash::types::shaperecords::curved_edge_record::CurvedEdgeRecord;
use crate::flash::types::shaperecords::end_shape_record::EndShapeRecord;
use crate::flash::types::shaperecords::shape_record::ShapeRecord;
use crate::flash::types::shaperecords::straight_edge_record::StraightEdgeRecord;
use crate::flash::types::shaperecords::style_change_record::StyleChangeRecord;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads one GRADRECORD (Java `readGRADRECORD`).
    pub fn read_grad_record(&mut self, shape_num: i32) -> Result<GradRecord, EndOfStreamException> {
        let ratio = self.read_ui8()?;
        let (color, in_shape3) = if shape_num >= 3 {
            (self.read_rgba()?, true)
        } else {
            (Rgba::from_rgb(&self.read_rgb()?), false)
        };
        Ok(GradRecord {
            ratio,
            in_shape3,
            color,
        })
    }

    /// Reads one GRADIENT (Java `readGRADIENT`).
    pub fn read_gradient(&mut self, shape_num: i32) -> Result<Gradient, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB long (always fits)"
        )]
        let spread_mode = self.read_ub(2)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB long (always fits)"
        )]
        let interpolation_mode = self.read_ub(2)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB[4] count (always fits)"
        )]
        let num_gradients = self.read_ub(4)? as i32;
        let mut gradient_records: Vec<GradRecord> = Vec::new();
        for _ in 0..num_gradients.max(0) {
            gradient_records.push(self.read_grad_record(shape_num)?);
        }
        Ok(Gradient {
            spread_mode,
            interpolation_mode,
            gradient_records,
        })
    }

    /// Reads one FOCALGRADIENT (Java
    /// `readFOCALGRADIENT`).
    pub fn read_focal_gradient(
        &mut self,
        shape_num: i32,
    ) -> Result<FocalGradient, EndOfStreamException> {
        let base = self.read_gradient(shape_num)?;
        let focal_point = self.read_fixed8()?;
        Ok(FocalGradient {
            spread_mode: base.spread_mode,
            interpolation_mode: base.interpolation_mode,
            gradient_records: base.gradient_records,
            focal_point,
        })
    }

    /// Reads one FILLSTYLE (Java `readFILLSTYLE`).
    pub fn read_fill_style(&mut self, shape_num: i32) -> Result<FillStyle, EndOfStreamException> {
        let fill_style_type = self.read_ui8()?;
        let in_shape3 = shape_num >= 3;
        let mut ret = FillStyle {
            fill_style_type,
            in_shape3,
            ..FillStyle::default()
        };
        if fill_style_type == FillStyle::SOLID {
            ret.color = Some(if shape_num >= 3 {
                self.read_rgba()?
            } else {
                Rgba::from_rgb(&self.read_rgb()?)
            });
        }
        if fill_style_type == FillStyle::LINEAR_GRADIENT
            || fill_style_type == FillStyle::RADIAL_GRADIENT
            || fill_style_type == FillStyle::FOCAL_RADIAL_GRADIENT
        {
            ret.gradient_matrix = Some(self.read_matrix()?);
        }
        if fill_style_type == FillStyle::LINEAR_GRADIENT
            || fill_style_type == FillStyle::RADIAL_GRADIENT
        {
            ret.gradient = Some(FillGradient::Gradient(self.read_gradient(shape_num)?));
        }
        if fill_style_type == FillStyle::FOCAL_RADIAL_GRADIENT {
            ret.gradient = Some(FillGradient::Focal(self.read_focal_gradient(shape_num)?));
        }
        if fill_style_type == FillStyle::REPEATING_BITMAP
            || fill_style_type == FillStyle::CLIPPED_BITMAP
            || fill_style_type == FillStyle::NON_SMOOTHED_REPEATING_BITMAP
            || fill_style_type == FillStyle::NON_SMOOTHED_CLIPPED_BITMAP
        {
            ret.bitmap_id = self.read_ui16()?;
            ret.bitmap_matrix = Some(self.read_matrix()?);
        }
        Ok(ret)
    }

    /// Reads one FILLSTYLEARRAY (Java
    /// `readFILLSTYLEARRAY`; UI16 count escape for
    /// shapeNum > 1 upstream).
    pub fn read_fill_style_array(
        &mut self,
        shape_num: i32,
    ) -> Result<FillStyleArray, EndOfStreamException> {
        let mut fill_style_count = self.read_ui8()?;
        if shape_num > 1 && fill_style_count == 0xff {
            fill_style_count = self.read_ui16()?;
        }
        let mut fill_styles: Vec<FillStyle> = Vec::new();
        for _ in 0..fill_style_count.max(0) {
            fill_styles.push(self.read_fill_style(shape_num)?);
        }
        Ok(FillStyleArray { fill_styles })
    }

    /// Reads one LINESTYLE (Java `readLINESTYLE`).
    pub fn read_line_style(&mut self, shape_num: i32) -> Result<LineStyle, EndOfStreamException> {
        let width = self.read_ui16()?;
        let color = if shape_num == 1 || shape_num == 2 {
            Some(Rgba::from_rgb(&self.read_rgb()?))
        } else if shape_num == 3 {
            Some(self.read_rgba()?)
        } else {
            None
        };
        Ok(LineStyle { width, color })
    }

    /// Reads one LINESTYLE2 (Java `readLINESTYLE2`).
    pub fn read_line_style2(&mut self, shape_num: i32) -> Result<LineStyle2, EndOfStreamException> {
        let mut ret = LineStyle2 {
            width: self.read_ui16()?,
            start_cap_style: self.read_ub_field(2)?,
            join_style: self.read_ub_field(2)?,
            has_fill_flag: self.read_ub(1)? == 1,
            no_h_scale_flag: self.read_ub(1)? == 1,
            no_v_scale_flag: self.read_ub(1)? == 1,
            pixel_hinting_flag: self.read_ub(1)? == 1,
            reserved: self.read_ub_field(5)?,
            no_close: self.read_ub(1)? == 1,
            end_cap_style: self.read_ub_field(2)?,
            ..LineStyle2::default()
        };
        if ret.join_style == LineStyle2::MITER_JOIN {
            ret.miter_limit_factor = self.read_ufixed8()?;
        }
        if ret.has_fill_flag {
            ret.fill_type = Some(Box::new(self.read_fill_style(shape_num)?));
        } else {
            ret.color = Some(self.read_rgba()?);
        }
        Ok(ret)
    }

    /// Reads one LINESTYLEARRAY (Java
    /// `readLINESTYLEARRAY`).
    pub fn read_line_style_array(
        &mut self,
        shape_num: i32,
    ) -> Result<LineStyleArray, EndOfStreamException> {
        let mut line_style_count = self.read_ui8()?;
        if line_style_count == 0xff {
            line_style_count = self.read_ui16()?;
        }
        if shape_num <= 3 {
            let mut line_styles: Vec<LineStyle> = Vec::new();
            for _ in 0..line_style_count.max(0) {
                line_styles.push(self.read_line_style(shape_num)?);
            }
            Ok(LineStyleArray::V1(line_styles))
        } else {
            let mut line_styles2: Vec<LineStyle2> = Vec::new();
            for _ in 0..line_style_count.max(0) {
                line_styles2.push(self.read_line_style2(shape_num)?);
            }
            Ok(LineStyleArray::V2(line_styles2))
        }
    }

    /// Reads one SHAPERECORD (Java
    /// `readSHAPERECORD`, private upstream).
    pub fn read_shape_record(
        &mut self,
        fill_bits: i32,
        line_bits: i32,
        shape_num: i32,
        morph_shape: bool,
    ) -> Result<ShapeRecord, EndOfStreamException> {
        let type_flag = self.read_ub(1)?;
        if type_flag == 0 {
            let state_new_styles = self.read_ub(1)? == 1;
            let state_line_style = self.read_ub(1)? == 1;
            let state_fill_style1 = self.read_ub(1)? == 1;
            let state_fill_style0 = self.read_ub(1)? == 1;
            let state_move_to = self.read_ub(1)? == 1;
            if !state_new_styles
                && !state_line_style
                && !state_fill_style1
                && !state_fill_style0
                && !state_move_to
            {
                return Ok(ShapeRecord::End(EndShapeRecord::default()));
            }
            let mut scr = StyleChangeRecord {
                state_new_styles,
                state_line_style,
                state_fill_style1,
                state_fill_style0,
                state_move_to,
                ..StyleChangeRecord::default()
            };
            if state_move_to {
                scr.move_bits = self.read_ub_field(5)?;
                scr.move_delta_x = self.read_sb_field(scr.move_bits)?;
                scr.move_delta_y = self.read_sb_field(scr.move_bits)?;
            }
            if state_fill_style0 {
                scr.fill_style0 = self.read_ub_field(fill_bits)?;
            }
            if state_fill_style1 {
                scr.fill_style1 = self.read_ub_field(fill_bits)?;
            }
            if state_line_style {
                scr.line_style = self.read_ub_field(line_bits)?;
            }
            if state_new_styles {
                if morph_shape {
                    return Err(EndOfStreamException {
                        message: "MorphShape should not have new styles.".to_string(),
                    });
                }
                scr.fill_styles = Some(self.read_fill_style_array(shape_num)?);
                scr.line_styles = Some(self.read_line_style_array(shape_num)?);
                scr.num_fill_bits = self.read_ub_field(4)?;
                scr.num_line_bits = self.read_ub_field(4)?;
            }
            Ok(ShapeRecord::StyleChange(scr))
        } else if self.read_ub(1)? == 1 {
            // Straight edge.
            let num_bits = self.read_ub_field(4)?;
            let general_line_flag = self.read_ub(1)? == 1;
            let vert_line_flag = if general_line_flag {
                false
            } else {
                self.read_ub(1)? == 1
            };
            let mut ser = StraightEdgeRecord {
                num_bits,
                general_line_flag,
                vert_line_flag,
                ..StraightEdgeRecord::default()
            };
            if general_line_flag || !vert_line_flag {
                ser.delta_x = self.read_sb_field(num_bits + 2)?;
            }
            if general_line_flag || vert_line_flag {
                ser.delta_y = self.read_sb_field(num_bits + 2)?;
            }
            Ok(ShapeRecord::Straight(ser))
        } else {
            // Curved edge.
            let num_bits = self.read_ub_field(4)?;
            let control_delta_x = self.read_sb_field(num_bits + 2)?;
            let control_delta_y = self.read_sb_field(num_bits + 2)?;
            let anchor_delta_x = self.read_sb_field(num_bits + 2)?;
            let anchor_delta_y = self.read_sb_field(num_bits + 2)?;
            Ok(ShapeRecord::Curved(CurvedEdgeRecord {
                num_bits,
                control_delta_x,
                control_delta_y,
                anchor_delta_x,
                anchor_delta_y,
            }))
        }
    }

    /// Reads SHAPERECORDs until the end marker
    /// (Java `readSHAPERECORDS`, private upstream).
    pub fn read_shape_records(
        &mut self,
        shape_num: i32,
        fill_bits: i32,
        line_bits: i32,
        morph_shape: bool,
    ) -> Result<Vec<ShapeRecord>, EndOfStreamException> {
        let mut ret: Vec<ShapeRecord> = Vec::new();
        let mut fill_bits = fill_bits;
        let mut line_bits = line_bits;
        loop {
            let record = self.read_shape_record(fill_bits, line_bits, shape_num, morph_shape)?;
            let is_end = record.is_end();
            if let ShapeRecord::StyleChange(scr) = &record
                && scr.state_new_styles
            {
                fill_bits = scr.num_fill_bits;
                line_bits = scr.num_line_bits;
            }
            ret.push(record);
            if is_end {
                break;
            }
        }
        self.align_byte();
        Ok(ret)
    }

    /// Reads one SHAPEWITHSTYLE (Java
    /// `readSHAPEWITHSTYLE`).
    pub fn read_shape_with_style(
        &mut self,
        shape_num: i32,
        morph_shape: bool,
    ) -> Result<ShapeWithStyle, EndOfStreamException> {
        let fill_styles = self.read_fill_style_array(shape_num)?;
        let line_styles = self.read_line_style_array(shape_num)?;
        let num_fill_bits = self.read_ub_field(4)?;
        let num_line_bits = self.read_ub_field(4)?;
        let shape_records =
            self.read_shape_records(shape_num, num_fill_bits, num_line_bits, morph_shape)?;
        Ok(ShapeWithStyle {
            fill_styles,
            line_styles,
            num_fill_bits,
            num_line_bits,
            shape_records,
        })
    }

    /// Reads one KERNINGRECORD (Java
    /// `readKERNINGRECORD`).
    pub fn read_kerning_record(
        &mut self,
        wide_codes: bool,
    ) -> Result<KerningRecord, EndOfStreamException> {
        let (font_kerning_code1, font_kerning_code2) = if wide_codes {
            (self.read_ui16()?, self.read_ui16()?)
        } else {
            (self.read_ui8()?, self.read_ui8()?)
        };
        Ok(KerningRecord {
            font_kerning_code1,
            font_kerning_code2,
            font_kerning_adjustment: self.read_si16()?,
        })
    }

    /// UB field as int (Java `(int) readUB`).
    fn read_ub_field(&mut self, n_bits: i32) -> Result<i32, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the small UB long (always fits)"
        )]
        Ok(self.read_ub(n_bits)? as i32)
    }

    /// SB field as int (Java `(int) readSB`).
    fn read_sb_field(&mut self, n_bits: i32) -> Result<i32, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the SB long (32-bit edge truncates like Java)"
        )]
        Ok(self.read_sb(n_bits)? as i32)
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Morph-shape readers of `SWFInputStream`
//! (layout split): MORPHGRADRECORD/GRADIENT/
//! FOCALGRADIENT, MORPHFILLSTYLE(+ARRAY),
//! MORPHLINESTYLE/LINESTYLE2(+ARRAY) and SHAPE —
//! ported statement-for-statement.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::line_style2::LineStyle2;
use crate::flash::types::morph_fill_style::{MorphFillGradient, MorphFillStyle};
use crate::flash::types::morph_fill_style_array::MorphFillStyleArray;
use crate::flash::types::morph_focal_gradient::MorphFocalGradient;
use crate::flash::types::morph_grad_record::MorphGradRecord;
use crate::flash::types::morph_gradient::MorphGradient;
use crate::flash::types::morph_line_style::MorphLineStyle;
use crate::flash::types::morph_line_style_array::MorphLineStyleArray;
use crate::flash::types::morph_line_style2::MorphLineStyle2;
use crate::flash::types::shape::Shape;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads one MORPHGRADRECORD (Java
    /// `readMORPHGRADRECORD`).
    pub fn read_morph_grad_record(&mut self) -> Result<MorphGradRecord, EndOfStreamException> {
        Ok(MorphGradRecord {
            start_ratio: self.read_ui8()?,
            start_color: self.read_rgba()?,
            end_ratio: self.read_ui8()?,
            end_color: self.read_rgba()?,
        })
    }

    /// Morph gradient header fields (shared by the
    /// plain/focal readers).
    fn read_morph_gradient_header(
        &mut self,
    ) -> Result<(i32, i32, Vec<MorphGradRecord>), EndOfStreamException> {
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
        let mut gradient_records: Vec<MorphGradRecord> = Vec::new();
        for _ in 0..num_gradients.max(0) {
            gradient_records.push(self.read_morph_grad_record()?);
        }
        Ok((spread_mode, interpolation_mode, gradient_records))
    }

    /// Reads one MORPHGRADIENT (Java `readMORPHGRADIENT`).
    pub fn read_morph_gradient(&mut self) -> Result<MorphGradient, EndOfStreamException> {
        let (spread_mode, interpolation_mode, gradient_records) =
            self.read_morph_gradient_header()?;
        Ok(MorphGradient {
            spread_mode,
            interpolation_mode,
            gradient_records,
        })
    }

    /// Reads one MORPHFOCALGRADIENT (Java
    /// `readMORPHFOCALGRADIENT`).
    pub fn read_morph_focal_gradient(
        &mut self,
    ) -> Result<MorphFocalGradient, EndOfStreamException> {
        let (spread_mode, interpolation_mode, gradient_records) =
            self.read_morph_gradient_header()?;
        let start_focal_point = self.read_fixed8()?;
        let end_focal_point = self.read_fixed8()?;
        Ok(MorphFocalGradient {
            spread_mode,
            interpolation_mode,
            gradient_records,
            start_focal_point,
            end_focal_point,
        })
    }

    /// Reads one MORPHFILLSTYLE (Java
    /// `readMORPHFILLSTYLE`).
    pub fn read_morph_fill_style(&mut self) -> Result<MorphFillStyle, EndOfStreamException> {
        let fill_style_type = self.read_ui8()?;
        let mut ret = MorphFillStyle {
            fill_style_type,
            ..MorphFillStyle::default()
        };
        if fill_style_type == MorphFillStyle::SOLID {
            ret.start_color = Some(self.read_rgba()?);
            ret.end_color = Some(self.read_rgba()?);
        }
        if fill_style_type == MorphFillStyle::LINEAR_GRADIENT
            || fill_style_type == MorphFillStyle::RADIAL_GRADIENT
            || fill_style_type == MorphFillStyle::FOCAL_RADIAL_GRADIENT
        {
            ret.start_gradient_matrix = Some(self.read_matrix()?);
            ret.end_gradient_matrix = Some(self.read_matrix()?);
        }
        if fill_style_type == MorphFillStyle::LINEAR_GRADIENT
            || fill_style_type == MorphFillStyle::RADIAL_GRADIENT
        {
            ret.gradient = Some(MorphFillGradient::Gradient(self.read_morph_gradient()?));
        }
        if fill_style_type == MorphFillStyle::FOCAL_RADIAL_GRADIENT {
            ret.gradient = Some(MorphFillGradient::Focal(self.read_morph_focal_gradient()?));
        }
        if fill_style_type == MorphFillStyle::REPEATING_BITMAP
            || fill_style_type == MorphFillStyle::CLIPPED_BITMAP
            || fill_style_type == MorphFillStyle::NON_SMOOTHED_REPEATING_BITMAP
            || fill_style_type == MorphFillStyle::NON_SMOOTHED_CLIPPED_BITMAP
        {
            ret.bitmap_id = self.read_ui16()?;
            ret.start_bitmap_matrix = Some(self.read_matrix()?);
            ret.end_bitmap_matrix = Some(self.read_matrix()?);
        }
        Ok(ret)
    }

    /// Reads one MORPHFILLSTYLEARRAY (Java
    /// `readMORPHFILLSTYLEARRAY`).
    pub fn read_morph_fill_style_array(
        &mut self,
    ) -> Result<MorphFillStyleArray, EndOfStreamException> {
        let mut fill_style_count = self.read_ui8()?;
        if fill_style_count == 0xff {
            fill_style_count = self.read_ui16()?;
        }
        let mut fill_styles: Vec<MorphFillStyle> = Vec::new();
        for _ in 0..fill_style_count.max(0) {
            fill_styles.push(self.read_morph_fill_style()?);
        }
        Ok(MorphFillStyleArray { fill_styles })
    }

    /// Reads one MORPHLINESTYLE (Java
    /// `readMORPHLINESTYLE`).
    pub fn read_morph_line_style(&mut self) -> Result<MorphLineStyle, EndOfStreamException> {
        Ok(MorphLineStyle {
            start_width: self.read_ui16()?,
            end_width: self.read_ui16()?,
            start_color: self.read_rgba()?,
            end_color: self.read_rgba()?,
        })
    }

    /// Reads one MORPHLINESTYLE2 (Java
    /// `readMORPHLINESTYLE2`).
    pub fn read_morph_line_style2(&mut self) -> Result<MorphLineStyle2, EndOfStreamException> {
        let mut ret = MorphLineStyle2 {
            start_width: self.read_ui16()?,
            end_width: self.read_ui16()?,
            start_cap_style: self.read_ub_field_morph(2)?,
            join_style: self.read_ub_field_morph(2)?,
            has_fill_flag: self.read_ub(1)? == 1,
            no_h_scale_flag: self.read_ub(1)? == 1,
            no_v_scale_flag: self.read_ub(1)? == 1,
            pixel_hinting_flag: self.read_ub(1)? == 1,
            reserved: self.read_ub_field_morph(5)?,
            no_close: self.read_ub(1)? == 1,
            end_cap_style: self.read_ub_field_morph(2)?,
            ..MorphLineStyle2::default()
        };
        if ret.join_style == LineStyle2::MITER_JOIN {
            ret.miter_limit_factor = self.read_ufixed8()?;
        }
        if ret.has_fill_flag {
            ret.fill_type = Some(Box::new(self.read_morph_fill_style()?));
        } else {
            ret.start_color = Some(self.read_rgba()?);
            ret.end_color = Some(self.read_rgba()?);
        }
        Ok(ret)
    }

    /// Reads one MORPHLINESTYLEARRAY (Java
    /// `readMORPHLINESTYLEARRAY`; other morph
    /// shape numbers leave both arrays empty
    /// upstream).
    pub fn read_morph_line_style_array(
        &mut self,
        morph_shape_num: i32,
    ) -> Result<MorphLineStyleArray, EndOfStreamException> {
        let mut line_style_count = self.read_ui8()?;
        if line_style_count == 0xff {
            line_style_count = self.read_ui16()?;
        }
        if morph_shape_num == 1 {
            let mut line_styles: Vec<MorphLineStyle> = Vec::new();
            for _ in 0..line_style_count.max(0) {
                line_styles.push(self.read_morph_line_style()?);
            }
            Ok(MorphLineStyleArray::V1(line_styles))
        } else {
            let mut line_styles2: Vec<MorphLineStyle2> = Vec::new();
            if morph_shape_num == 2 {
                for _ in 0..line_style_count.max(0) {
                    line_styles2.push(self.read_morph_line_style2()?);
                }
            }
            Ok(MorphLineStyleArray::V2(line_styles2))
        }
    }

    /// Reads one SHAPE (Java `readSHAPE`).
    pub fn read_shape(
        &mut self,
        shape_num: i32,
        morph_shape: bool,
    ) -> Result<Shape, EndOfStreamException> {
        let num_fill_bits = self.read_ub_field_morph(4)?;
        let num_line_bits = self.read_ub_field_morph(4)?;
        let shape_records =
            self.read_shape_records(shape_num, num_fill_bits, num_line_bits, morph_shape)?;
        Ok(Shape {
            num_fill_bits,
            num_line_bits,
            shape_records,
        })
    }

    /// UB field as int (Java `(int) readUB`).
    fn read_ub_field_morph(&mut self, n_bits: i32) -> Result<i32, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the small UB long (always fits)"
        )]
        Ok(self.read_ub(n_bits)? as i32)
    }
}

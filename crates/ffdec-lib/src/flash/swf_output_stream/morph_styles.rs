// SPDX-License-Identifier: LGPL-3.0-or-later
//! Morph fill/line-style writers of
//! `SWFOutputStream` (Java lines 1852-2038),
//! split from `styles` for the layout limit.

use crate::flash::types::morph_fill_style::{MorphFillGradient, MorphFillStyle};
use crate::flash::types::morph_fill_style_array::MorphFillStyleArray;
use crate::flash::types::morph_focal_gradient::MorphFocalGradient;
use crate::flash::types::morph_grad_record::MorphGradRecord;
use crate::flash::types::morph_gradient::MorphGradient;
use crate::flash::types::morph_line_style::MorphLineStyle;
use crate::flash::types::morph_line_style_array::MorphLineStyleArray;
use crate::flash::types::morph_line_style2::MorphLineStyle2;

use super::styles::{matrix_or_default, rgba_or_default};
use super::{SwfOutputResult, SwfOutputStream};

impl SwfOutputStream {
    /// Writes MORPHFILLSTYLE (Java
    /// `writeMORPHFILLSTYLE`, line 1852).
    pub fn write_morph_fill_style(
        &mut self,
        value: &MorphFillStyle,
        shape_num: i32,
    ) -> SwfOutputResult<()> {
        self.write_ui8(value.fill_style_type)?;
        if value.fill_style_type == MorphFillStyle::SOLID {
            let start = rgba_or_default(value.start_color);
            let end = rgba_or_default(value.end_color);
            self.write_rgba(&start)?;
            self.write_rgba(&end)?;
        }
        if value.fill_style_type == MorphFillStyle::LINEAR_GRADIENT
            || value.fill_style_type == MorphFillStyle::RADIAL_GRADIENT
            || value.fill_style_type == MorphFillStyle::FOCAL_RADIAL_GRADIENT
        {
            let start = matrix_or_default(value.start_gradient_matrix.as_ref());
            let end = matrix_or_default(value.end_gradient_matrix.as_ref());
            self.write_matrix(&start)?;
            self.write_matrix(&end)?;
        }
        if (value.fill_style_type == MorphFillStyle::LINEAR_GRADIENT
            || value.fill_style_type == MorphFillStyle::RADIAL_GRADIENT)
            && let Some(MorphFillGradient::Gradient(gradient)) = &value.gradient
        {
            self.write_morph_gradient(gradient, shape_num)?;
        }
        if value.fill_style_type == MorphFillStyle::FOCAL_RADIAL_GRADIENT
            && let Some(MorphFillGradient::Focal(gradient)) = &value.gradient
        {
            self.write_morph_focal_gradient(gradient, shape_num)?;
        }
        if value.fill_style_type == MorphFillStyle::REPEATING_BITMAP
            || value.fill_style_type == MorphFillStyle::CLIPPED_BITMAP
            || value.fill_style_type == MorphFillStyle::NON_SMOOTHED_REPEATING_BITMAP
            || value.fill_style_type == MorphFillStyle::NON_SMOOTHED_CLIPPED_BITMAP
        {
            self.write_ui16(value.bitmap_id)?;
            let start = matrix_or_default(value.start_bitmap_matrix.as_ref());
            let end = matrix_or_default(value.end_bitmap_matrix.as_ref());
            self.write_matrix(&start)?;
            self.write_matrix(&end)?;
        }
        Ok(())
    }

    /// Writes MORPHFILLSTYLEARRAY (Java
    /// `writeMORPHFILLSTYLEARRAY`, line 1889).
    pub fn write_morph_fill_style_array(
        &mut self,
        value: &MorphFillStyleArray,
        shape_num: i32,
    ) -> SwfOutputResult<()> {
        let count = i32::try_from(value.fill_styles.len()).unwrap_or(i32::MAX);
        if count >= 0xff {
            self.write_ui8(0xff)?;
            self.write_ui16(count)?;
        } else {
            self.write_ui8(count)?;
        }
        for style in &value.fill_styles {
            self.write_morph_fill_style(style, shape_num)?;
        }
        Ok(())
    }

    /// Writes MORPHGRADIENT (Java
    /// `writeMORPHGRADIENT`, line 1909).
    pub fn write_morph_gradient(
        &mut self,
        value: &MorphGradient,
        _shape_num: i32,
    ) -> SwfOutputResult<()> {
        self.write_ub(2, i64::from(value.spread_mode))?;
        self.write_ub(2, i64::from(value.interpolation_mode))?;
        self.write_ub(
            4,
            i64::try_from(value.gradient_records.len()).unwrap_or(i64::MAX),
        )?;
        for record in &value.gradient_records {
            self.write_morph_grad_record(record)?;
        }
        Ok(())
    }

    /// Writes MORPHFOCALGRADIENT (Java
    /// `writeMORPHFOCALGRADIENT`, line 1930).
    pub fn write_morph_focal_gradient(
        &mut self,
        value: &MorphFocalGradient,
        _shape_num: i32,
    ) -> SwfOutputResult<()> {
        self.write_ub(2, i64::from(value.spread_mode))?;
        self.write_ub(2, i64::from(value.interpolation_mode))?;
        self.write_ub(
            4,
            i64::try_from(value.gradient_records.len()).unwrap_or(i64::MAX),
        )?;
        for record in &value.gradient_records {
            self.write_morph_grad_record(record)?;
        }
        self.write_fixed8(value.start_focal_point)?;
        self.write_fixed8(value.end_focal_point)
    }

    /// Writes MORPHGRADRECORD (Java
    /// `writeMORPHGRADRECORD`, line 1947).
    pub fn write_morph_grad_record(&mut self, value: &MorphGradRecord) -> SwfOutputResult<()> {
        self.write_ui8(value.start_ratio)?;
        self.write_rgba(&value.start_color)?;
        self.write_ui8(value.end_ratio)?;
        self.write_rgba(&value.end_color)
    }

    /// Writes MORPHLINESTYLE (Java
    /// `writeMORPHLINESTYLE`, line 1961).
    pub fn write_morph_line_style(
        &mut self,
        value: &MorphLineStyle,
        _shape_num: i32,
    ) -> SwfOutputResult<()> {
        self.write_ui16(value.start_width)?;
        self.write_ui16(value.end_width)?;
        self.write_rgba(&value.start_color)?;
        self.write_rgba(&value.end_color)
    }

    /// Writes MORPHLINESTYLE2 (Java
    /// `writeMORPHLINESTYLE2`, line 1976).
    pub fn write_morph_line_style2(
        &mut self,
        value: &MorphLineStyle2,
        shape_num: i32,
    ) -> SwfOutputResult<()> {
        self.write_ui16(value.start_width)?;
        self.write_ui16(value.end_width)?;
        self.write_ub(2, i64::from(value.start_cap_style))?;
        self.write_ub(2, i64::from(value.join_style))?;
        self.write_ub(1, i32::from(value.has_fill_flag).into())?;
        self.write_ub(1, i32::from(value.no_h_scale_flag).into())?;
        self.write_ub(1, i32::from(value.no_v_scale_flag).into())?;
        self.write_ub(1, i32::from(value.pixel_hinting_flag).into())?;
        self.write_ub(5, i64::from(value.reserved))?;
        self.write_ub(1, i32::from(value.no_close).into())?;
        self.write_ub(2, i64::from(value.end_cap_style))?;
        if value.join_style == MorphLineStyle2::MITER_JOIN {
            self.write_ufixed8(value.miter_limit_factor)?;
        }
        if !value.has_fill_flag {
            let start = rgba_or_default(value.start_color);
            let end = rgba_or_default(value.end_color);
            self.write_rgba(&start)?;
            self.write_rgba(&end)?;
        } else if let Some(fill) = &value.fill_type {
            self.write_morph_fill_style(fill, shape_num)?;
        }
        Ok(())
    }

    /// Writes MORPHLINESTYLEARRAY (Java
    /// `writeMORPHLINESTYLEARRAY`, line 2006).
    pub fn write_morph_line_style_array(
        &mut self,
        value: &MorphLineStyleArray,
        shape_num: i32,
    ) -> SwfOutputResult<()> {
        if shape_num == 1 {
            let styles: &[MorphLineStyle] = match value {
                MorphLineStyleArray::V1(styles) => styles,
                MorphLineStyleArray::V2(_) => &[],
            };
            let count = i32::try_from(styles.len()).unwrap_or(i32::MAX);
            if count >= 0xff {
                self.write_ui8(0xff)?;
                self.write_ui16(count)?;
            } else {
                self.write_ui8(count)?;
            }
            for style in styles {
                self.write_morph_line_style(style, shape_num)?;
            }
        } else if shape_num == 2 {
            let styles: &[MorphLineStyle2] = match value {
                MorphLineStyleArray::V1(_) => &[],
                MorphLineStyleArray::V2(styles) => styles,
            };
            let count = i32::try_from(styles.len()).unwrap_or(i32::MAX);
            if count >= 0xff {
                self.write_ui8(0xff)?;
                self.write_ui16(count)?;
            } else {
                self.write_ui8(count)?;
            }
            for style in styles {
                self.write_morph_line_style2(style, shape_num)?;
            }
        }
        Ok(())
    }
}

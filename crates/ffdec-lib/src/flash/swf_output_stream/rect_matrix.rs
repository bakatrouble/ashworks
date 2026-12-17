// SPDX-License-Identifier: LGPL-3.0-or-later
//! RECT/MATRIX/CXFORM writers of
//! `SWFOutputStream` (Java lines 652-988).
//! `_debugCopy` enlargements omitted (see `mod`).

use crate::flash::types::cxform::Cxform;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rect::Rect;

use super::{SwfOutputResult, SwfOutputStream};

fn truncate_to31_bit(value: i32) -> i32 {
    // Java truncateTo31Bit (line 686), preserved as
    // written (0x3fffffff bound).
    value.clamp(-0x3fff_ffff, 0x3fff_ffff)
}

impl SwfOutputStream {
    /// Writes RECT (Java `writeRECT`, line 652).
    pub fn write_rect(&mut self, value: &Rect) -> SwfOutputResult<()> {
        let x_min = truncate_to31_bit(value.x_min);
        let x_max = truncate_to31_bit(value.x_max);
        let y_min = truncate_to31_bit(value.y_min);
        let y_max = truncate_to31_bit(value.y_max);
        let mut n_bits = 0;
        n_bits = Self::enlarge_bit_count_s(n_bits, x_min);
        n_bits = Self::enlarge_bit_count_s(n_bits, x_max);
        n_bits = Self::enlarge_bit_count_s(n_bits, y_min);
        n_bits = Self::enlarge_bit_count_s(n_bits, y_max);
        self.write_ub(5, i64::from(n_bits))?;
        self.write_sb(n_bits, i64::from(x_min))?;
        self.write_sb(n_bits, i64::from(x_max))?;
        self.write_sb(n_bits, i64::from(y_min))?;
        self.write_sb(n_bits, i64::from(y_max))?;
        self.align_byte();
        Ok(())
    }

    /// Writes MATRIX (Java `writeMatrix`, line 856;
    /// Java name is `writeMatrix` for this type).
    pub fn write_matrix(&mut self, value: &Matrix) -> SwfOutputResult<()> {
        self.write_ub(1, i32::from(value.has_scale).into())?;
        if value.has_scale {
            let mut n_bits = 0;
            n_bits = Self::enlarge_bit_count_s(n_bits, value.get_scale_x_integer());
            n_bits = Self::enlarge_bit_count_s(n_bits, value.get_scale_y_integer());
            self.write_ub(5, i64::from(n_bits))?;
            self.write_fb(n_bits, f64::from(value.scale_x))?;
            self.write_fb(n_bits, f64::from(value.scale_y))?;
        }
        self.write_ub(1, i32::from(value.has_rotate).into())?;
        if value.has_rotate {
            let mut n_bits = 0;
            n_bits = Self::enlarge_bit_count_s(n_bits, value.get_rotate_skew0_integer());
            n_bits = Self::enlarge_bit_count_s(n_bits, value.get_rotate_skew1_integer());
            self.write_ub(5, i64::from(n_bits))?;
            self.write_fb(n_bits, f64::from(value.rotate_skew0))?;
            self.write_fb(n_bits, f64::from(value.rotate_skew1))?;
        }
        let mut n_translate_bits = 0;
        n_translate_bits = Self::enlarge_bit_count_s(n_translate_bits, value.translate_x);
        n_translate_bits = Self::enlarge_bit_count_s(n_translate_bits, value.translate_y);
        self.write_ub(5, i64::from(n_translate_bits))?;
        self.write_sb(n_translate_bits, i64::from(value.translate_x))?;
        self.write_sb(n_translate_bits, i64::from(value.translate_y))?;
        self.align_byte();
        Ok(())
    }

    /// Writes CXFORM (Java `writeCXFORM`, line 907).
    pub fn write_cxform(&mut self, value: &Cxform) -> SwfOutputResult<()> {
        self.write_ub(1, i32::from(value.has_add_terms).into())?;
        self.write_ub(1, i32::from(value.has_mult_terms).into())?;
        let mut n_bits = 1;
        if value.has_mult_terms {
            n_bits = Self::enlarge_bit_count_s(n_bits, value.red_mult_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.green_mult_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.blue_mult_term);
        }
        if value.has_add_terms {
            n_bits = Self::enlarge_bit_count_s(n_bits, value.red_add_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.green_add_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.blue_add_term);
        }
        self.write_ub(4, i64::from(n_bits))?;
        if value.has_mult_terms {
            self.write_sb(n_bits, i64::from(value.red_mult_term))?;
            self.write_sb(n_bits, i64::from(value.green_mult_term))?;
            self.write_sb(n_bits, i64::from(value.blue_mult_term))?;
        }
        if value.has_add_terms {
            self.write_sb(n_bits, i64::from(value.red_add_term))?;
            self.write_sb(n_bits, i64::from(value.green_add_term))?;
            self.write_sb(n_bits, i64::from(value.blue_add_term))?;
        }
        self.align_byte();
        Ok(())
    }

    /// Writes CXFORMWITHALPHA (Java
    /// `writeCXFORMWITHALPHA`, line 946).
    pub fn write_cxform_with_alpha(&mut self, value: &CxformWithAlpha) -> SwfOutputResult<()> {
        self.write_ub(1, i32::from(value.has_add_terms).into())?;
        self.write_ub(1, i32::from(value.has_mult_terms).into())?;
        let mut n_bits = 1;
        if value.has_mult_terms {
            n_bits = Self::enlarge_bit_count_s(n_bits, value.red_mult_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.green_mult_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.blue_mult_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.alpha_mult_term);
        }
        if value.has_add_terms {
            n_bits = Self::enlarge_bit_count_s(n_bits, value.red_add_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.green_add_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.blue_add_term);
            n_bits = Self::enlarge_bit_count_s(n_bits, value.alpha_add_term);
        }
        self.write_ub(4, i64::from(n_bits))?;
        if value.has_mult_terms {
            self.write_sb(n_bits, i64::from(value.red_mult_term))?;
            self.write_sb(n_bits, i64::from(value.green_mult_term))?;
            self.write_sb(n_bits, i64::from(value.blue_mult_term))?;
            self.write_sb(n_bits, i64::from(value.alpha_mult_term))?;
        }
        if value.has_add_terms {
            self.write_sb(n_bits, i64::from(value.red_add_term))?;
            self.write_sb(n_bits, i64::from(value.green_add_term))?;
            self.write_sb(n_bits, i64::from(value.blue_add_term))?;
            self.write_sb(n_bits, i64::from(value.alpha_add_term))?;
        }
        self.align_byte();
        Ok(())
    }
}

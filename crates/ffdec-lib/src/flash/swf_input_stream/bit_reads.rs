// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bit-level readers of `SWFInputStream` (layout
//! split of the `mod` module): `readUB`/`readSB`/
//! `readFB`, `readRECT` and `readEncodedU32`,
//! ported statement-for-statement.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::cxform::Cxform;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::lang_code::LangCode;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rect::Rect;
use crate::flash::types::sound_envelope::SoundEnvelope;
use crate::flash::types::sound_info::SoundInfo;
use crate::flash::types::zone_data::ZoneData;
use crate::flash::types::zone_record::ZoneRecord;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads UB[nBits] (Java `readUB`).
    pub fn read_ub(&mut self, n_bits: i32) -> Result<i64, EndOfStreamException> {
        if n_bits == 0 {
            return Ok(0);
        }
        self.read_ub_internal(n_bits)
    }

    /// Java `readUBInternal` (MSB-first bit order).
    fn read_ub_internal(&mut self, n_bits: i32) -> Result<i64, EndOfStreamException> {
        if n_bits == 0 {
            return Ok(0);
        }
        let mut ret: i64 = 0;
        if self.bit_pos == 0 {
            self.temp_byte = self.read_no_bit_reset()?;
        }
        for bit in 0..n_bits {
            let nb = i64::from((self.temp_byte >> (7 - self.bit_pos)) & 1);
            ret += nb << (n_bits - 1 - bit);
            self.bit_pos += 1;
            if self.bit_pos == 8 {
                self.bit_pos = 0;
                if bit != n_bits - 1 {
                    self.temp_byte = self.read_no_bit_reset()?;
                }
            }
        }
        Ok(ret)
    }

    /// Reads SB[nBits] (Java `readSB`).
    pub fn read_sb(&mut self, n_bits: i32) -> Result<i64, EndOfStreamException> {
        if n_bits == 0 {
            return Ok(0);
        }
        self.read_sb_internal(n_bits)
    }

    /// Java `readSBInternal` (sign extension by
    /// shift; oversized shifts mask like Java `int`).
    fn read_sb_internal(&mut self, n_bits: i32) -> Result<i64, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB long before sign extension"
        )]
        let uval = self.read_ub_internal(n_bits)? as i32;
        let shift = 32 - n_bits;
        Ok(i64::from(
            uval.wrapping_shl(shift.cast_unsigned())
                .wrapping_shr(shift.cast_unsigned()),
        ))
    }

    /// Reads FB[nBits] (Java `readFB`).
    #[expect(
        clippy::cast_precision_loss,
        reason = "Java converts the SB long to float the same way"
    )]
    pub fn read_fb(&mut self, n_bits: i32) -> Result<f32, EndOfStreamException> {
        if n_bits == 0 {
            return Ok(0.0);
        }
        let val = self.read_sb_internal(n_bits)?;
        Ok(val as f32 / 65536.0)
    }

    /// Reads one RECT (Java `readRECT`).
    pub fn read_rect(&mut self) -> Result<Rect, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 5-bit UB value (always fits)"
        )]
        let n_bits = self.read_ub(5)? as i32;
        let mut ret = Rect {
            nbits: n_bits,
            ..Rect::default()
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of SB values (sign-extended UB of <=31 bits; 32-bit edge truncates like Java)"
        )]
        {
            ret.x_min = self.read_sb(n_bits)? as i32;
            ret.x_max = self.read_sb(n_bits)? as i32;
            ret.y_min = self.read_sb(n_bits)? as i32;
            ret.y_max = self.read_sb(n_bits)? as i32;
        }
        self.align_byte();
        Ok(ret)
    }

    /// Reads one EncodedU32 (Java
    /// `readEncodedU32`, variable-length with
    /// continuation bits).
    pub fn read_encoded_u32(&mut self) -> Result<i64, EndOfStreamException> {
        let mut result: i64 = i64::from(self.read_ex()?);
        if (result & 0x0000_0080) == 0 {
            return Ok(result);
        }
        result = (result & 0x0000_007f) | (i64::from(self.read_ex()?) << 7);
        if (result & 0x0000_4000) == 0 {
            return Ok(result);
        }
        result = (result & 0x0000_3fff) | (i64::from(self.read_ex()?) << 14);
        if (result & 0x0020_0000) == 0 {
            return Ok(result);
        }
        result = (result & 0x001f_ffff) | (i64::from(self.read_ex()?) << 21);
        if (result & 0x1000_0000) == 0 {
            return Ok(result);
        }
        result = (result & 0x0fff_ffff) | ((i64::from(self.read_ex()?) & 0x0f) << 28);
        Ok(result)
    }

    /// Reads one SOUNDINFO (Java `readSOUNDINFO`).
    pub fn read_sound_info(&mut self) -> Result<SoundInfo, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB[2] reserved long"
        )]
        let reserved = self.read_ub(2)? as i32;
        let sync_stop = self.read_ub(1)? == 1;
        let sync_no_multiple = self.read_ub(1)? == 1;
        let has_envelope = self.read_ub(1)? == 1;
        let has_loops = self.read_ub(1)? == 1;
        let has_out_point = self.read_ub(1)? == 1;
        let has_in_point = self.read_ub(1)? == 1;
        let in_point = if has_in_point { self.read_ui32()? } else { 0 };
        let out_point = if has_out_point { self.read_ui32()? } else { 0 };
        let loop_count = if has_loops { self.read_ui16()? } else { 0 };
        let envelope_records = if has_envelope {
            let env_points = self.read_ui8()?;
            let mut records: Vec<SoundEnvelope> = Vec::new();
            for _ in 0..env_points {
                records.push(self.read_sound_envelope()?);
            }
            records
        } else {
            Vec::new()
        };
        Ok(SoundInfo {
            reserved,
            sync_stop,
            sync_no_multiple,
            has_envelope,
            has_loops,
            has_out_point,
            has_in_point,
            in_point,
            out_point,
            loop_count,
            envelope_records,
        })
    }

    /// Reads one SOUNDENVELOPE (Java
    /// `readSOUNDENVELOPE`).
    pub fn read_sound_envelope(&mut self) -> Result<SoundEnvelope, EndOfStreamException> {
        Ok(SoundEnvelope {
            pos44: self.read_ui32()?,
            left_level: self.read_ui16()?,
            right_level: self.read_ui16()?,
        })
    }

    /// Reads one LANGCODE (Java `readLANGCODE`:
    /// single UI8).
    pub fn read_lang_code(&mut self) -> Result<LangCode, EndOfStreamException> {
        Ok(LangCode::new(self.read_ui8()?))
    }

    /// Reads one ZONERECORD (Java `readZONERECORD`;
    /// the reserved UB[6] is consumed and dropped
    /// like upstream).
    pub fn read_zone_record(&mut self) -> Result<ZoneRecord, EndOfStreamException> {
        let num_zone_data = self.read_ui8()?;
        let mut zonedata: Vec<ZoneData> = Vec::new();
        for _ in 0..num_zone_data {
            zonedata.push(self.read_zone_data()?);
        }
        let _reserved = self.read_ub(6)?;
        let zone_mask_y = self.read_ub(1)? == 1;
        let zone_mask_x = self.read_ub(1)? == 1;
        Ok(ZoneRecord {
            zonedata,
            zone_mask_x,
            zone_mask_y,
        })
    }

    /// Reads one ZONEDATA (Java `readZONEDATA`).
    pub fn read_zone_data(&mut self) -> Result<ZoneData, EndOfStreamException> {
        Ok(ZoneData {
            alignment_coordinate: self.read_float16()?,
            range: self.read_float16()?,
        })
    }

    /// Reads one CXFORMWITHALPHA (Java
    /// `readCXFORMWITHALPHA`).
    pub fn read_cxform_with_alpha(&mut self) -> Result<CxformWithAlpha, EndOfStreamException> {
        let has_add_terms = self.read_ub(1)? == 1;
        let has_mult_terms = self.read_ub(1)? == 1;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 4-bit Nbits long (always fits)"
        )]
        let nbits = self.read_ub(4)? as i32;
        let mut ret = CxformWithAlpha::new();
        ret.has_add_terms = has_add_terms;
        ret.has_mult_terms = has_mult_terms;
        ret.nbits = nbits;
        if has_mult_terms {
            ret.red_mult_term = self.read_cxform_term(nbits)?;
            ret.green_mult_term = self.read_cxform_term(nbits)?;
            ret.blue_mult_term = self.read_cxform_term(nbits)?;
            ret.alpha_mult_term = self.read_cxform_term(nbits)?;
        }
        if has_add_terms {
            ret.red_add_term = self.read_cxform_term(nbits)?;
            ret.green_add_term = self.read_cxform_term(nbits)?;
            ret.blue_add_term = self.read_cxform_term(nbits)?;
            ret.alpha_add_term = self.read_cxform_term(nbits)?;
        }
        self.align_byte();
        Ok(ret)
    }

    /// Reads one CXFORM (Java `readCXFORM`).
    pub fn read_cxform(&mut self) -> Result<Cxform, EndOfStreamException> {
        let has_add_terms = self.read_ub(1)? == 1;
        let has_mult_terms = self.read_ub(1)? == 1;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 4-bit Nbits long (always fits)"
        )]
        let nbits = self.read_ub(4)? as i32;
        let mut ret = Cxform {
            has_add_terms,
            has_mult_terms,
            nbits,
            ..Cxform::default()
        };
        if has_mult_terms {
            ret.red_mult_term = self.read_cxform_term(nbits)?;
            ret.green_mult_term = self.read_cxform_term(nbits)?;
            ret.blue_mult_term = self.read_cxform_term(nbits)?;
        }
        if has_add_terms {
            ret.red_add_term = self.read_cxform_term(nbits)?;
            ret.green_add_term = self.read_cxform_term(nbits)?;
            ret.blue_add_term = self.read_cxform_term(nbits)?;
        }
        self.align_byte();
        Ok(ret)
    }

    /// Reads one MATRIX (Java `readMatrix`).
    pub fn read_matrix(&mut self) -> Result<Matrix, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 5-bit UB long (always fits)"
        )]
        let read_count =
            |sis: &mut Self| -> Result<i32, EndOfStreamException> { Ok(sis.read_ub(5)? as i32) };
        let has_scale = self.read_ub(1)? == 1;
        let mut ret = Matrix {
            has_scale,
            ..Matrix::default()
        };
        if has_scale {
            let n_scale_bits = read_count(self)?;
            ret.scale_x = self.read_fb(n_scale_bits)?;
            ret.scale_y = self.read_fb(n_scale_bits)?;
            ret.n_scale_bits = n_scale_bits;
        }
        let has_rotate = self.read_ub(1)? == 1;
        ret.has_rotate = has_rotate;
        if has_rotate {
            let n_rotate_bits = read_count(self)?;
            ret.rotate_skew0 = self.read_fb(n_rotate_bits)?;
            ret.rotate_skew1 = self.read_fb(n_rotate_bits)?;
            ret.n_rotate_bits = n_rotate_bits;
        }
        let n_translate_bits = read_count(self)?;
        ret.translate_x = self.read_cxform_term(n_translate_bits)?;
        ret.translate_y = self.read_cxform_term(n_translate_bits)?;
        ret.n_translate_bits = n_translate_bits;
        self.align_byte();
        Ok(ret)
    }

    /// One signed CXFORM term (Java `(int)
    /// readSB(Nbits)` casts).
    fn read_cxform_term(&mut self, nbits: i32) -> Result<i32, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the SB long (32-bit edge truncates like Java)"
        )]
        Ok(self.read_sb(nbits)? as i32)
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bit-level readers of `SWFInputStream` (layout
//! split of the `mod` module): `readUB`/`readSB`/
//! `readFB`, `readRECT` and `readEncodedU32`,
//! ported statement-for-statement.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::rect::Rect;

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
        #[allow(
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
    #[allow(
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
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the 5-bit UB value (always fits)"
        )]
        let n_bits = self.read_ub(5)? as i32;
        let mut ret = Rect {
            nbits: n_bits,
            ..Rect::default()
        };
        #[allow(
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
}

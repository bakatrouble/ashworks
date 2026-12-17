// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bit writers of `SWFOutputStream` (Java lines
//! 563-855): UB/SB/FB plus the bit-count statics.
//! `_debugCopy` enlargements omitted (module doc).

use crate::flash::value_too_large_exception::ValueTooLargeException;

use super::{SwfOutputResult, SwfOutputStream};

impl SwfOutputStream {
    /// Writes UB[nBits] (Java `writeUB`, line 563).
    pub fn write_ub(&mut self, n_bits: i32, value: i64) -> SwfOutputResult<()> {
        if !Self::fits_in_ub(n_bits, value) {
            return Err(ValueTooLargeException::new(&format!("UB[{n_bits}]"), value).into());
        }
        self.write_nb_internal(n_bits, value);
        Ok(())
    }

    /// Writes SB[nBits] (Java `writeSB`, line 624).
    pub fn write_sb(&mut self, n_bits: i32, value: i64) -> SwfOutputResult<()> {
        if !Self::fits_in_sb(n_bits, value) {
            return Err(ValueTooLargeException::new(&format!("SB[{n_bits}]"), value).into());
        }
        self.write_nb_internal(n_bits, value);
        Ok(())
    }

    /// Writes FB[nBits] (Java `writeFB`, line 638).
    pub fn write_fb(&mut self, n_bits: i32, value: f64) -> SwfOutputResult<()> {
        if n_bits == 0 {
            return Ok(());
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (long)(value * (1 << 16)); cast truncates like Java"
        )]
        let long_val = (value * f64::from(1 << 16)) as i64;
        self.write_sb(n_bits, long_val)
    }

    fn write_nb_internal(&mut self, n_bits: i32, value: i64) {
        // Java writeNBInternal (line 604): MSB-first
        // into tempByte; private fields are reached
        // through the in-crate methods below.
        for bit in 0..n_bits {
            let nb = ((value >> (n_bits - 1 - bit)) & 1) as i32;
            self.push_bit(nb);
        }
    }

    /// Whether the value fits in SB[nBits] (Java
    /// static `fitsInSB`, line 590). The Java
    /// `nBits == 0` shift quirk (masked shift 63)
    /// makes every value fit; preserved here.
    #[must_use]
    pub fn fits_in_sb(n_bits: i32, value: i64) -> bool {
        if n_bits <= 0 {
            return true;
        }
        if n_bits >= 64 {
            return true;
        }
        let min = -1i64 << (n_bits - 1);
        let max = (1i64 << (n_bits - 1)) - 1;
        value >= min && value <= max
    }

    /// Whether the value fits in UB[nBits] (Java
    /// static `fitsInUB`, line 590 in the port's
    /// RECT citations; Java line 597).
    #[must_use]
    pub fn fits_in_ub(n_bits: i32, value: i64) -> bool {
        if n_bits < 0 {
            return false;
        }
        if n_bits >= 64 {
            return value >= 0;
        }
        let max = (1i64 << n_bits) - 1;
        value >= 0 && value <= max
    }

    /// Bits needed for a signed value (Java private
    /// `getNeededBitsS(int)`, line 714).
    #[must_use]
    pub fn get_needed_bits_s_single(value: i32) -> i32 {
        let mut counter: i32 = 32;
        let mut mask: u32 = 0x8000_0000;
        let val = value.unsigned_abs();
        while (val & mask) == 0 && counter > 0 {
            mask >>= 1;
            counter -= 1;
        }
        counter + 1
    }

    /// Bits needed for unsigned values (Java static
    /// `getNeededBitsS(int, int...)`, line 732).
    #[must_use]
    pub fn get_needed_bits_s(values: &[i32]) -> i32 {
        let mut n_bits = 0;
        for value in values {
            n_bits = Self::enlarge_bit_count_s(n_bits, *value);
        }
        n_bits
    }

    /// Bits needed for an unsigned value (Java
    /// static `getNeededBitsU(int)`, line 747;
    /// `Math.abs` overflow quirk preserved via
    /// `wrapping_abs`).
    #[must_use]
    pub fn get_needed_bits_u_single(value: i32) -> i32 {
        if value == 0 {
            return 0;
        }
        let value = i64::from(value.wrapping_abs());
        let mut x: i64 = 1;
        let mut n_bits = 1;
        while n_bits <= 64 {
            x <<= 1;
            if x > value {
                break;
            }
            n_bits += 1;
        }
        n_bits
    }

    /// Bits needed for unsigned values (Java static
    /// `getNeededBitsU(int, int...)`, line 772).
    #[must_use]
    pub fn get_needed_bits_u(values: &[i32]) -> i32 {
        let mut n_bits = 0;
        for value in values {
            n_bits = Self::enlarge_bit_count_u(n_bits, *value);
        }
        n_bits
    }

    /// Unsigned size in bits (Java static
    /// `unsignedSize`, line 788).
    #[must_use]
    pub fn unsigned_size(value: i32) -> i32 {
        let val = if value < 0 {
            value.wrapping_neg().wrapping_sub(1).cast_unsigned()
        } else {
            value.cast_unsigned()
        };
        let mut counter: i32 = 32;
        let mut mask: u32 = 0x8000_0000;
        while (val & mask) == 0 && counter > 0 {
            mask >>= 1;
            counter -= 1;
        }
        counter
    }

    /// Bits needed for a fixed-point value (Java
    /// static `getNeededBitsF`, line 806).
    #[must_use]
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) value cast truncates like Java"
    )]
    pub fn get_needed_bits_f(value: f32) -> i32 {
        let k = value as i32;
        Self::get_needed_bits_s_single(k) + 16
    }

    /// Enlarges a signed bit count (Java static
    /// `enlargeBitCountS`, line 821).
    #[must_use]
    pub fn enlarge_bit_count_s(current_bit_count: i32, value: i32) -> i32 {
        if value == 0 {
            return current_bit_count;
        }
        let needed_new = Self::get_needed_bits_s_single(value);
        if needed_new > current_bit_count {
            needed_new
        } else {
            current_bit_count
        }
    }

    /// Enlarges an unsigned bit count (Java static
    /// `enlargeBitCountU`, line 839).
    #[must_use]
    pub fn enlarge_bit_count_u(current_bit_count: i32, value: i32) -> i32 {
        if value == 0 {
            return current_bit_count;
        }
        let needed_new = Self::get_needed_bits_u_single(value);
        if needed_new > current_bit_count {
            needed_new
        } else {
            current_bit_count
        }
    }

    fn push_bit(&mut self, nb: i32) {
        // Java writeNBInternal bit loop body
        // (line 604): accumulate MSB-first, flush a
        // full byte.
        self.temp_byte += nb * (1 << (7 - self.bit_pos));
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.bit_pos = 0;
            let byte = self.temp_byte;
            self.temp_byte = 0;
            self.write(byte);
        }
    }
}

impl SwfOutputStream {
    fn write_long(&mut self, value: i64) {
        // Java writeLong (line 408): buffer[0..4] hold
        // the high 32 bits little-endian, buffer[4..8]
        // the low 32 bits little-endian (preserved as
        // written upstream).
        let mut bytes = [0u8; 8];
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Java writeLong casts each 32-bit half to a byte; halves are exact"
        )]
        let hi = (value >> 32) as u32;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "Java writeLong casts each 32-bit half to a byte; halves are exact"
        )]
        let lo = value as u32;
        bytes[0..4].copy_from_slice(&hi.to_le_bytes());
        bytes[4..8].copy_from_slice(&lo.to_le_bytes());
        self.write_bytes(&bytes);
    }

    /// Writes DOUBLE (Java `writeDOUBLE`, line 428).
    pub fn write_double(&mut self, value: f64) {
        self.write_long(value.to_bits().cast_signed());
    }

    /// Writes FLOAT (Java `writeFLOAT`, line 438).
    pub fn write_float(&mut self, value: f32) -> SwfOutputResult<()> {
        self.write_ui32(i64::from(value.to_bits()))
    }

    /// Writes FLOAT16 (Java `writeFLOAT16`,
    /// line 448).
    pub fn write_float16(&mut self, value: f32) -> SwfOutputResult<()> {
        self.write_ui16(Self::float_to_raw_int16_bits(value))
    }

    /// Float to raw half bits (Java static
    /// `floatToRawInt16Bits`, line 457).
    #[must_use]
    #[allow(
        clippy::cast_possible_wrap,
        reason = "Java int bit assembly; wrapped halves are the format"
    )]
    pub fn float_to_raw_int16_bits(value: f32) -> i32 {
        let bits = value.to_bits();
        let sign = ((bits >> 16) & 0x8000) as i32;
        let exponent = ((bits >> 23) & 0xff) as i32;
        let mut mantissa = (bits & 0x7f_ffff) as i32;
        if exponent == 0xff {
            if mantissa == 0 {
                sign | 0x7c00
            } else {
                let half_mantissa = mantissa >> 13;
                sign | 0x7c00 | if half_mantissa == 0 { 1 } else { half_mantissa }
            }
        } else {
            let mut half_exponent = exponent - 127 + 15;
            if half_exponent >= 0x1f {
                sign | 0x7c00
            } else if half_exponent <= 0 {
                if half_exponent < -10 {
                    sign
                } else {
                    mantissa |= 0x0080_0000;
                    let shift = 14 - half_exponent;
                    let mut half_mantissa = mantissa >> shift;
                    let remainder = mantissa & ((1 << shift) - 1);
                    let halfway = 1 << (shift - 1);
                    if remainder > halfway || (remainder == halfway && (half_mantissa & 1) != 0) {
                        half_mantissa += 1;
                    }
                    sign | half_mantissa
                }
            } else {
                let mut half_mantissa = mantissa >> 13;
                let remainder = mantissa & 0x1fff;
                if remainder > 0x1000 || (remainder == 0x1000 && (half_mantissa & 1) != 0) {
                    half_mantissa += 1;
                    if half_mantissa == 0x400 {
                        half_mantissa = 0;
                        half_exponent += 1;
                        if half_exponent == 0x1f {
                            return sign | 0x7c00;
                        }
                    }
                }
                sign | (half_exponent << 10) | half_mantissa
            }
        }
    }
}

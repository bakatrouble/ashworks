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

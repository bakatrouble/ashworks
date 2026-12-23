// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constructor of `EcmaNumberToString`
//! (EcmaNumberToString.java:157-589): special cases,
//! the long-fitting easy case, hard-case setup and the
//! long hard loop. Java `long` bit patterns ride in u64
//! (`bits`) with wrapping/signed reinterpretation exactly
//! where Java arithmetic is signed (the long hard loop).

use super::big_path::{HardOutcome, hard_big_loop, n_bits_power_of_5};
use super::{
    EXP_BIAS, EXP_MASK, EXP_ONE, EXP_SHIFT, EcmaNumberToString, FRACT_HOB, FRACT_MASK,
    MAX_SMALL_BIN_EXP, MIN_SMALL_BIN_EXP, POWERS_OF_5, ZEROES, infinity_digits, nan_digits,
};
use crate::flash::ecma::number_to_string::big_path::HardBigLoopArgs;
use crate::numconv::{sat_i32, wrap_i32, wrap_i32_u32, wrap_i32_u64, wrap_i32_usize};

impl EcmaNumberToString {
    /// Java constructor (EcmaNumberToString.java:157-298
    /// setup/easy case, :436-505 hard-case setup/long
    /// loop, :566-589 shared tail).
    #[must_use]
    pub fn new(value: f64) -> Self {
        // Double as bits.
        let mut bits = value.to_bits();
        let upper = (bits >> 32) as u32;
        let is_negative = (wrap_i32_u32(upper)) < 0;
        let mut exponent =
            i32::try_from((upper >> (EXP_SHIFT - 32)) & EXP_MASK as u32).unwrap_or(i32::MAX);
        bits &= FRACT_MASK;

        // Detect NaN / Infinity.
        if let Some(special) = Self::from_special(bits, exponent, is_negative) {
            return special;
        }

        let n_significant_bits: i32;

        // Detect denormalized value.
        if exponent == 0 {
            // Normalize value, using highest significant bit as HOB.
            while bits & FRACT_HOB == 0 {
                bits <<= 1;
                exponent -= 1;
            }
            n_significant_bits = EXP_SHIFT + exponent + 1;
            exponent += 1;
        } else {
            bits |= FRACT_HOB;
            n_significant_bits = EXP_SHIFT + 1;
        }

        // Unbias exponent (represents bit shift).
        exponent -= EXP_BIAS;

        let n_fract_bits = Self::count_significant_bits(bits);
        let n_tiny_bits = std::cmp::max(0, n_fract_bits - exponent - 1);

        if let Some(easy) = Self::easy_case(
            bits,
            exponent,
            n_significant_bits,
            is_negative,
            n_fract_bits,
        ) {
            return easy;
        }

        // Hard case (EcmaNumberToString.java:436-505 setup).
        let setup = Self::hard_setup(
            bits,
            exponent,
            n_tiny_bits,
            n_fract_bits,
            n_significant_bits,
        );
        let HardLongLoopArgs {
            bits,
            b5,
            b2,
            s5,
            s2,
            m5,
            m2,
            dec_exponent,
        } = setup;

        let b_bits = n_fract_bits + b2 + n_bits_power_of_5(b5);
        let ten_s_bits = s2 + 1 + n_bits_power_of_5(s5 + 1);

        let outcome = if b_bits < 64 && ten_s_bits < 64 {
            hard_long_loop(&HardLongLoopArgs {
                bits,
                b5,
                b2,
                s5,
                s2,
                m5,
                m2,
                dec_exponent,
            })
        } else {
            hard_big_loop(&HardBigLoopArgs {
                bits,
                b5,
                b2,
                s5,
                s2,
                m5,
                m2,
                dec_exponent,
            })
        };

        let mut result = Self {
            is_nan: false,
            is_negative,
            decimal_exponent: outcome.decimal_exponent,
            digits: outcome.digits,
            n_digits: outcome.n_digits,
        };

        // Last digit rounds based on the stopping condition.
        if outcome.high {
            if outcome.low {
                if outcome.low_digit_difference == 0 {
                    // Tie: round up iff last digit is odd. (Java
                    // indexes digits[nDigits-1] unconditionally;
                    // nDigits==0 cannot carry a digit to round.)
                    if result.n_digits > 0 && (result.digits[result.n_digits - 1] & 1) != 0 {
                        result.roundup();
                    }
                } else if outcome.low_digit_difference > 0 {
                    result.roundup();
                }
            } else {
                result.roundup();
            }
        }
        result
    }

    /// NaN/infinity/zero cases of [`Self::new`].
    fn from_special(bits: u64, exponent: i32, is_negative: bool) -> Option<Self> {
        if exponent == EXP_MASK {
            let (digits, is_negative) = if bits == 0 {
                (infinity_digits(), is_negative)
            } else {
                (nan_digits(), false)
            };
            return Some(Self {
                is_nan: true,
                is_negative,
                decimal_exponent: 0,
                n_digits: digits.len(),
                digits,
            });
        }
        if exponent == 0 && bits == 0 {
            return Some(Self {
                is_nan: false,
                is_negative,
                decimal_exponent: 0,
                digits: ZEROES.to_vec(),
                n_digits: 1,
            });
        }
        None
    }

    /// Easy case of [`Self::new`]
    /// (EcmaNumberToString.java:230-298).
    fn easy_case(
        mut bits: u64,
        exponent: i32,
        n_significant_bits: i32,
        is_negative: bool,
        n_fract_bits: i32,
    ) -> Option<Self> {
        let n_tiny_bits = std::cmp::max(0, n_fract_bits - exponent - 1);
        if !(MIN_SMALL_BIN_EXP..=MAX_SMALL_BIN_EXP).contains(&exponent)
            || n_tiny_bits >= wrap_i32_usize(POWERS_OF_5.len())
            || (n_fract_bits + super::N_BITS_POWER_OF_5[n_tiny_bits as usize]) >= 64
            || n_tiny_bits != 0
        {
            return None;
        }
        let mut half_ulp: u64 = if exponent > n_significant_bits {
            1u64 << (exponent - n_significant_bits - 1)
        } else {
            0
        };
        if exponent >= EXP_SHIFT {
            bits <<= exponent - EXP_SHIFT;
        } else {
            bits >>= EXP_SHIFT - exponent;
        }
        let mut i: i32 = 0;
        while half_ulp >= 10 {
            i += 1;
            half_ulp /= 10;
        }
        let mut dec_exp: i32 = 0;
        if i != 0 {
            // 10^i == 5^i * 2^i
            let power_of_10 = POWERS_OF_5[i as usize] << i;
            let residue = bits % power_of_10;
            bits /= power_of_10;
            dec_exp += i;
            if residue >= (power_of_10 >> 1) {
                bits += 1;
            }
        }
        let mut digits0 = [0u8; 26];
        let mut digitno: i32 = 19;
        let mut c = wrap_i32_u64(bits % 10);
        bits /= 10;
        while c == 0 {
            dec_exp += 1;
            c = wrap_i32_u64(bits % 10);
            bits /= 10;
        }
        while bits != 0 {
            digits0[digitno as usize] = (c + i32::from(b'0')) as u8;
            digitno -= 1;
            dec_exp += 1;
            c = wrap_i32_u64(bits % 10);
            bits /= 10;
        }
        digits0[digitno as usize] = (c + i32::from(b'0')) as u8;
        let ndigits = (20 - digitno) as usize;
        let digits = digits0[digitno as usize..digitno as usize + ndigits].to_vec();
        Some(Self {
            is_nan: false,
            is_negative,
            decimal_exponent: dec_exp + 1,
            digits,
            n_digits: ndigits,
        })
    }

    /// Hard-case setup of [`Self::new`]
    /// (EcmaNumberToString.java:436-505 setup).
    fn hard_setup(
        mut bits: u64,
        exponent: i32,
        n_tiny_bits: i32,
        n_fract_bits: i32,
        n_significant_bits: i32,
    ) -> HardLongLoopArgs {
        let d2 = f64::from_bits(EXP_ONE | (bits & !FRACT_HOB));
        #[expect(
            clippy::approx_constant,
            reason = "(int) Math.floor(...) narrowing; the log10(2) estimate literal bits are load-bearing for exact digit generation"
        )]
        let dec_exponent = sat_i32(
            ((d2 - 1.5) * 0.289_529_654
                + 0.176_091_259
                + f64::from(exponent) * 0.301_029_995_663_981)
                .floor(),
        );

        let b5 = std::cmp::max(0, -dec_exponent);
        let mut b2 = b5 + n_tiny_bits + exponent;
        let s5 = std::cmp::max(0, dec_exponent);
        let mut s2 = s5 + n_tiny_bits;
        let m5 = b5;
        let mut m2 = b2 - n_significant_bits;

        // Shift out the trailing zeros of the fraction bits.
        bits >>= EXP_SHIFT + 1 - n_fract_bits;
        b2 -= n_fract_bits - 1;
        let common2factor = std::cmp::min(b2, s2);
        b2 -= common2factor;
        s2 -= common2factor;
        m2 -= common2factor;

        // HACK for exact powers of two (see Java comment).
        if n_fract_bits == 1 {
            m2 -= 1;
        }
        if m2 < 0 {
            b2 -= m2;
            s2 -= m2;
            m2 = 0;
        }
        HardLongLoopArgs {
            bits,
            b5,
            b2,
            s5,
            s2,
            m5,
            m2,
            dec_exponent,
        }
    }
}

/// Arguments for [`hard_long_loop`].
struct HardLongLoopArgs {
    pub bits: u64,
    pub b5: i32,
    pub b2: i32,
    pub s5: i32,
    pub s2: i32,
    pub m5: i32,
    pub m2: i32,
    pub dec_exponent: i32,
}

/// Java hard case, long branch (EcmaNumberToString.java:474-505).
/// Java `long` arithmetic is signed with wraparound; values
/// ride in i64 to reproduce the signed comparisons.
#[must_use]
fn hard_long_loop(args: &HardLongLoopArgs) -> HardOutcome {
    let HardLongLoopArgs {
        bits,
        b5,
        b2,
        s5,
        s2,
        m5,
        m2,
        mut dec_exponent,
    } = *args;
    #[expect(
        clippy::cast_possible_wrap,
        reason = "long bit patterns are reinterpreted as signed (wrapping)"
    )]
    let mut b = ((bits.wrapping_mul(POWERS_OF_5[b5 as usize])) << b2) as i64;
    #[expect(
        clippy::cast_possible_wrap,
        reason = "long bit patterns are reinterpreted as signed (wrapping)"
    )]
    let s = (POWERS_OF_5[s5 as usize] << s2) as i64;
    #[expect(
        clippy::cast_possible_wrap,
        reason = "long bit patterns are reinterpreted as signed (wrapping)"
    )]
    let mut m = (POWERS_OF_5[m5 as usize] << m2) as i64;
    let tens = s.wrapping_mul(10);

    // Unrolled first iteration.
    let mut digits0 = vec![0u8; 32];
    let mut ndigit = 0usize;
    let mut q = wrap_i32(b / s);
    b = 10i64.wrapping_mul(b % s);
    m = m.wrapping_mul(10);
    let mut low = b < m;
    let mut high = b.wrapping_add(m) > tens;

    if q == 0 && !high {
        dec_exponent -= 1;
    } else {
        digits0[ndigit] = b'0' + q as u8;
        ndigit += 1;
    }

    if !(-3..8).contains(&dec_exponent) {
        high = false;
        low = false;
    }

    while !low && !high {
        q = wrap_i32(b / s);
        b = 10i64.wrapping_mul(b % s);
        m = m.wrapping_mul(10);

        if m > 0 {
            low = b < m;
            high = b.wrapping_add(m) > tens;
        } else {
            low = true;
            high = true;
        }

        if low && q == 0 {
            break;
        }
        digits0[ndigit] = b'0' + q as u8;
        ndigit += 1;
    }

    let low_digit_difference = b.wrapping_shl(1).wrapping_sub(tens);

    digits0.truncate(ndigit);
    HardOutcome {
        digits: digits0,
        n_digits: ndigit,
        decimal_exponent: dec_exponent + 1,
        high,
        low,
        low_digit_difference,
    }
}

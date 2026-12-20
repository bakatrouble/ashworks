// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.ecma.EcmaNumberToString`
//! (790 lines; refinement of OpenJDK `FloatingDecimal`).
//! Split for the <400-line layout limit: this file holds
//! the struct, tables, `roundup` and the `toString`
//! rendering (EcmaNumberToString.java:725-790);
//! `construction` holds the constructor (easy case +
//! hard-case setup/long path, :157-589);
//! `big_path` holds the `BigInteger` cache/helpers and
//! the hard-case big loop (:450-589, :590-693).

#[expect(
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "Java int/long narrowing casts replicated (exponents and digit quotients are range-checked by construction)"
)]
pub mod big_path;
#[expect(
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "Java int/long narrowing casts replicated (exponents and digit quotients are range-checked by construction)"
)]
pub mod construction;

use std::fmt;

/// IEEE-754 constants (EcmaNumberToString.java:56-63).
pub(super) const EXP_MASK: i32 = 0x7FF;
pub(super) const FRACT_MASK: u64 = 0x000F_FFFF_FFFF_FFFF;
pub(super) const EXP_SHIFT: i32 = 52;
pub(super) const EXP_BIAS: i32 = 1_023;
pub(super) const FRACT_HOB: u64 = 1 << EXP_SHIFT;
pub(super) const EXP_ONE: u64 = (EXP_BIAS as u64) << EXP_SHIFT;
pub(super) const MAX_SMALL_BIN_EXP: i32 = 62;
pub(super) const MIN_SMALL_BIN_EXP: i32 = -(63 / 3);

/// Powers of 5 fitting a long (EcmaNumberToString.java:68-96).
pub(super) const POWERS_OF_5: [u64; 27] = [
    1,
    5,
    25,
    125,
    625,
    3_125,
    15_625,
    78_125,
    390_625,
    1_953_125,
    9_765_625,
    48_828_125,
    244_140_625,
    1_220_703_125,
    6_103_515_625,
    30_517_578_125,
    152_587_890_625,
    762_939_453_125,
    3_814_697_265_625,
    19_073_486_328_125,
    95_367_431_640_625,
    476_837_158_203_125,
    2_384_185_791_015_625,
    11_920_928_955_078_125,
    59_604_644_775_390_625,
    298_023_223_876_953_125,
    1_490_116_119_384_765_625,
];

/// Approximately ceil(log2(powersOf5[i]))
/// (EcmaNumberToString.java:99-127).
pub(super) const N_BITS_POWER_OF_5: [i32; 27] = [
    0, 3, 5, 7, 10, 12, 14, 17, 19, 21, 24, 26, 28, 31, 33, 35, 38, 40, 42, 45, 47, 49, 52, 54, 56,
    59, 61,
];

/// Digits for infinity (EcmaNumberToString.java:132).
const INFINITY_DIGITS: &[u8] = b"Infinity";
/// Digits for NaN (EcmaNumberToString.java:137).
const NAN_DIGITS: &[u8] = b"NaN";
/// Zeros used to pad result (EcmaNumberToString.java:142).
pub(super) const ZEROES: &[u8] = b"00000000000000000000";

/// Java `EcmaNumberToString.stringFor`
/// (EcmaNumberToString.java:150-152).
#[must_use]
pub fn string_for(value: f64) -> String {
    EcmaNumberToString::new(value).to_string()
}

/// ECMAScript number-to-string (Java `EcmaNumberToString`).
#[derive(Debug, Clone)]
pub struct EcmaNumberToString {
    /// Java `isNaN` (true for the Infinity/NaN exponent
    /// case; digits then print verbatim).
    is_nan: bool,
    /// Java `isNegative`.
    is_negative: bool,
    /// Java `decimalExponent`.
    decimal_exponent: i32,
    /// Java `digits`.
    digits: Vec<u8>,
    /// Java `nDigits`.
    n_digits: usize,
}

impl EcmaNumberToString {
    /// Java `countSignificantBits`
    /// (EcmaNumberToString.java:590-597).
    #[expect(
        clippy::cast_possible_wrap,
        reason = "leading/trailing zero counts are <= 64 by construction"
    )]
    pub(super) fn count_significant_bits(bits: u64) -> i32 {
        if bits != 0 {
            64 - bits.leading_zeros() as i32 - bits.trailing_zeros() as i32
        } else {
            0
        }
    }

    /// Java `roundup` (EcmaNumberToString.java:694-719):
    /// increments the least significant digit, propagating
    /// carry (and shrinking the digit count while the
    /// decimal exponent is negative).
    fn roundup(&mut self) {
        let mut i = self.n_digits - 1;
        let mut q = self.digits[i];
        while q == b'9' && i > 0 {
            if self.decimal_exponent < 0 {
                self.n_digits -= 1;
            } else {
                self.digits[i] = b'0';
            }
            i -= 1;
            q = self.digits[i];
        }
        if q == b'9' {
            // Carryout! High-order 1, rest 0s, larger exp.
            self.decimal_exponent += 1;
            self.digits[0] = b'1';
            return;
        }
        self.digits[i] = q + 1;
    }

    /// Java `toString` (EcmaNumberToString.java:725-790).
    #[expect(
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "decimalExponent/digit values are range-checked by the branch conditions as written in Java"
    )]
    fn render(&self) -> String {
        let mut sb = String::with_capacity(32);
        if self.is_negative {
            sb.push('-');
        }
        if self.is_nan {
            sb.push_str(std::str::from_utf8(&self.digits[..self.n_digits]).unwrap_or_default());
        } else if self.decimal_exponent > 0 && self.decimal_exponent <= 21 {
            let char_length = std::cmp::min(self.n_digits as i32, self.decimal_exponent);
            sb.push_str(
                std::str::from_utf8(&self.digits[..char_length as usize]).unwrap_or_default(),
            );
            if char_length < self.decimal_exponent {
                let pad = (self.decimal_exponent - char_length) as usize;
                sb.push_str(
                    std::str::from_utf8(&ZEROES[..pad.min(ZEROES.len())]).unwrap_or_default(),
                );
            } else if (char_length as usize) < self.n_digits {
                sb.push('.');
                sb.push_str(
                    std::str::from_utf8(&self.digits[char_length as usize..self.n_digits])
                        .unwrap_or_default(),
                );
            }
        } else if self.decimal_exponent <= 0 && self.decimal_exponent > -6 {
            sb.push('0');
            sb.push('.');
            if self.decimal_exponent != 0 {
                let pad = (-self.decimal_exponent) as usize;
                sb.push_str(
                    std::str::from_utf8(&ZEROES[..pad.min(ZEROES.len())]).unwrap_or_default(),
                );
            }
            sb.push_str(std::str::from_utf8(&self.digits[..self.n_digits]).unwrap_or_default());
        } else {
            sb.push(self.digits[0] as char);
            if self.n_digits > 1 {
                sb.push('.');
                sb.push_str(
                    std::str::from_utf8(&self.digits[1..self.n_digits]).unwrap_or_default(),
                );
            }
            sb.push('e');
            let (exponent, mut e) = if self.decimal_exponent <= 0 {
                sb.push('-');
                let e = -self.decimal_exponent + 1;
                (e, e)
            } else {
                sb.push('+');
                let e = self.decimal_exponent - 1;
                (e, e)
            };
            if exponent > 99 {
                sb.push(((e / 100) as u8 + b'0') as char);
                e %= 100;
            }
            if exponent > 9 {
                sb.push(((e / 10) as u8 + b'0') as char);
                e %= 10;
            }
            sb.push((e as u8 + b'0') as char);
        }
        sb
    }
}

impl fmt::Display for EcmaNumberToString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render())
    }
}

/// Java `Long.numberOfLeadingZeros`/`numberOfTrailingZeros`
/// over u64 bits (EcmaNumberToString.java:590-597 helpers).
pub(super) fn infinity_digits() -> Vec<u8> {
    INFINITY_DIGITS.to_vec()
}

/// Java `nanDigits`.
pub(super) fn nan_digits() -> Vec<u8> {
    NAN_DIGITS.to_vec()
}

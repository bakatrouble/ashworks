// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (decode subset) of
//! `macromedia.asc.util.Decimal128` — the IEEE 754-2008
//! decimal128 (DPD) value type FFDec's pool carries
//! (`Decimal128.java:211-420` IEEERep reading half,
//! `:542-626` byte constructor, `:627-660` toString,
//! `:1152-1162` toActionScriptString). Only the
//! decompiler-consumed direction is ported: IEEE bytes ->
//! (flags, coefficient, scale) -> Java `BigDecimal`
//! rendering. Arithmetic/string constructors of the Java
//! class are NOT ported (no port consumer; the compiler
//! direction owns decimal128 creation via in-tree abc).
//! The DPD decode table lives in `decimal128_dpd_table`.

use num_bigint::BigUint;

use super::decimal128_dpd_table::dpd2_bin;

/// Java `DEC_NAN` (Decimal128.java:27).
pub(super) const DEC_NAN: u8 = 0x01;
/// Java `DEC_SNAN` (:28).
pub(super) const DEC_SNAN: u8 = 0x02;
/// Java `DEC_INF` (:29).
pub(super) const DEC_INF: u8 = 0x04;
/// Java `DEC_NEG` (:30).
pub(super) const DEC_NEG: u8 = 0x08;
/// Java `DEC_SPECIAL` (:32).
const DEC_SPECIAL: u8 = DEC_NAN | DEC_SNAN | DEC_INF;
/// Java `DECIMAL128_Bias` (:411).
const DECIMAL128_BIAS: i32 = 6176;
/// Java `mask[]` for `getUnit` overlap reads (:208-210).
const MASK: [u32; 11] = [
    0x000, 0x001, 0x003, 0x007, 0x00F, 0x01F, 0x03F, 0x07F, 0x0FF, 0x1FF, 0x3FF,
];

/// IEEE decimal128 value (Java `Decimal128`, decode
/// subset; see module doc).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decimal128 {
    /// Java `flags` (DEC_* bits).
    flags: u8,
    /// Java `value` unscaled coefficient (unsigned; the
    /// sign lives in `flags` exactly as upstream).
    coefficient: BigUint,
    /// Java `value` scale (`BigDecimal(coeff, scale)`).
    scale: i32,
}

/// IEEE representation reader state (Java
/// `Decimal128.IEEERep(byte[])` + `getUnit`,
/// Decimal128.java:211-420 reading half).
struct IeeeRep {
    /// Big-endian words (`data[0]` holds sign/combo).
    data: [u32; 4],
    /// State bits: negative/qNaN/sNaN/infinite.
    state: u8,
    exponent: i32,
    top_digit: u16,
    current_datum: i32,
    current_bit: i32,
}

impl IeeeRep {
    const NEGATIVE: u8 = 1 << 0;
    const Q_NAN: u8 = 1 << 1;
    const S_NAN: u8 = 1 << 2;
    const INFINITE: u8 = 1 << 3;

    fn negative(&self) -> bool {
        self.state & Self::NEGATIVE != 0
    }

    fn q_nan(&self) -> bool {
        self.state & Self::Q_NAN != 0
    }

    fn s_nan(&self) -> bool {
        self.state & Self::S_NAN != 0
    }

    fn infinite(&self) -> bool {
        self.state & Self::INFINITE != 0
    }
}

impl IeeeRep {
    #[expect(
        clippy::cast_possible_wrap,
        reason = "12-bit fields cast to i32 cannot wrap; int arithmetic replicated"
    )]
    fn new(rep: &[u8; 16]) -> Self {
        let mut data = [0u32; 4];
        for (word, chunk) in data.iter_mut().zip(rep.chunks(4)) {
            *word = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        let mut state = if data[0] & 0x8000_0000 != 0 {
            Self::NEGATIVE
        } else {
            0
        };
        let combo = (data[0] >> 26) & 0x1F;
        let (mut exponent, mut top_digit) = (0i32, 0u16);
        if combo == 0x1E {
            state |= Self::INFINITE;
        } else if combo == 0x1F {
            if data[0] & 0x0200_0000 != 0 {
                state |= Self::S_NAN;
            } else {
                state |= Self::Q_NAN;
            }
        } else {
            let exp_msb = if combo & 0x18 == 0x18 {
                top_digit = 8 + (combo & 0x01) as u16;
                (combo >> 1) & 0x3
            } else {
                top_digit = (combo & 0x7) as u16;
                combo >> 3
            };
            exponent = (((data[0] >> 14) & 0xFFF) as i32) | ((exp_msb as i32) << 12);
        }
        Self {
            data,
            state,
            exponent,
            top_digit,
            current_datum: -1,
            current_bit: 0,
        }
    }

    /// Java `getUnit()` (:362-387): top digit first, then
    /// 10-bit DPD units most-significant-first.
    #[expect(
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation,
        reason = "datum/bit state is non-negative after the first getUnit (int state replicated); result is a masked 10-bit unit"
    )]
    fn get_unit(&mut self) -> u16 {
        if self.current_datum == -1 {
            self.current_datum = 0;
            self.current_bit = 14;
            return self.top_digit;
        }
        // The 12-unit read in initFromIEEE never exceeds
        // datum 3 (Java throws IllegalArgumentException
        // past that; the port's fixed 12 reads are in range).
        let datum = self.current_datum as usize;
        let mut result: u32;
        if self.current_bit >= 10 {
            result = (self.data[datum] >> (self.current_bit - 10)) & 0x3FF;
            self.current_bit -= 10;
        } else {
            let overlap = 10 - self.current_bit;
            result = 0;
            if self.current_bit != 0 {
                result = (self.data[datum] & MASK[self.current_bit as usize]) << overlap;
            }
            self.current_datum += 1;
            let next = self.current_datum as usize;
            result |= self.data[next] >> (32 - overlap);
            self.current_bit = 32 - overlap;
        }
        dpd2_bin(result as u16)
    }
}

impl Decimal128 {
    /// Java `Decimal128(byte[])` via `initFromIEEE`
    /// (Decimal128.java:547-595), decode subset.
    #[must_use]
    pub fn from_ieee_bytes(rep: &[u8; 16]) -> Self {
        let mut ieee = IeeeRep::new(rep);
        let mut flags = if ieee.negative() { DEC_NEG } else { 0 };
        if ieee.q_nan() || ieee.s_nan() {
            flags |= if ieee.s_nan() { DEC_SNAN } else { DEC_NAN };
        } else if ieee.infinite() {
            flags |= DEC_INF;
            return Self {
                flags,
                coefficient: BigUint::from(0u32),
                scale: 0,
            };
        }
        // Coefficient assembly: 12 units of 3 digits,
        // leading zero units skipped (Java loop :574-589).
        let mut coefficient = BigUint::from(0u32);
        let mut leading_zeroes = true;
        for _ in 0..12 {
            let unit = u32::from(ieee.get_unit());
            if !leading_zeroes || unit != 0 {
                if leading_zeroes {
                    leading_zeroes = false;
                } else {
                    coefficient *= 1000u32;
                }
                coefficient += unit;
            }
        }
        let scale = if ieee.q_nan() || ieee.s_nan() {
            0
        } else {
            -(ieee.exponent - DECIMAL128_BIAS)
        };
        Self {
            flags,
            coefficient,
            scale,
        }
    }

    /// Zero value (Java `BigDecimalZERO` payload shape).
    #[must_use]
    pub fn zero() -> Self {
        Self {
            flags: 0,
            coefficient: BigUint::from(0u32),
            scale: 0,
        }
    }

    /// Java `isNaN()` (Decimal128.java:662-664).
    #[must_use]
    pub fn is_nan(&self) -> bool {
        self.flags & (DEC_NAN | DEC_SNAN) != 0
    }

    /// Java `isSNaN()` (:670-672).
    #[must_use]
    pub fn is_s_nan(&self) -> bool {
        self.flags & DEC_SNAN != 0
    }

    /// Java `isInfinite()` complement `isFinite` (:674-680):
    /// true iff not infinite.
    #[must_use]
    pub fn is_finite(&self) -> bool {
        self.flags & DEC_INF == 0
    }

    /// Java `isNegative()` (:682-684).
    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.flags & DEC_NEG != 0
    }

    /// Java `doubleValue()` (:615-625): NaN -> NaN,
    /// Inf -> ±Infinity, else the BigDecimal value.
    /// The port renders the plain form and parses it
    /// (Java BigDecimal.doubleValue saturates identically
    /// for out-of-range magnitudes).
    #[must_use]
    pub fn double_value(&self) -> f64 {
        if self.is_nan() {
            return f64::NAN;
        }
        if self.flags & DEC_INF != 0 {
            return if self.is_negative() {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
        self.value_to_plain_string()
            .parse::<f64>()
            .unwrap_or(f64::NAN)
    }

    /// Java `value.toPlainString()` for the stored
    /// BigDecimal (sign per the DEC_NEG-only finite
    /// negation in `initFromIEEE`).
    #[must_use]
    pub fn value_to_plain_string(&self) -> String {
        let negative = self.flags == DEC_NEG && self.coefficient != BigUint::from(0u32);
        big_decimal_plain_string(&self.coefficient, self.scale, negative)
    }

    /// Java `toActionScriptString()` (:1152-1162).
    #[must_use]
    pub fn to_action_script_string(&self) -> String {
        if self.is_nan() {
            return "NaN".to_string();
        }
        if self.flags & DEC_INF != 0 {
            return "Infinity".to_string();
        }
        format!("{}m", self.value_to_plain_string())
    }
}

impl std::fmt::Display for Decimal128 {
    /// Java `toString()` (:627-660).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut result = String::new();
        if self.flags & DEC_SPECIAL != 0 && self.flags & DEC_NEG != 0 {
            result.push('-');
        }
        if self.is_nan() {
            if self.is_s_nan() {
                result.push('S');
            }
            result.push_str("NaN");
            if self.coefficient != BigUint::from(0u32) {
                result.push_str(&self.coefficient.to_string());
            }
        } else if self.flags & DEC_INF != 0 {
            result.push_str("Infinity");
        } else {
            let zero = self.coefficient == BigUint::from(0u32);
            if self.flags & DEC_NEG != 0 && zero {
                result.push('-');
            }
            result.push_str(&big_decimal_to_string(
                &self.coefficient,
                self.scale,
                self.flags == DEC_NEG && !zero,
            ));
        }
        f.write_str(&result)
    }
}

/// Java `BigDecimal.toPlainString()` for
/// `unscaled * 10^-scale` (unscaled >= 0).
#[expect(
    clippy::cast_sign_loss,
    reason = "scale is positive in that branch (int scale replicated)"
)]
fn big_decimal_plain_string(unscaled: &BigUint, scale: i32, negative: bool) -> String {
    let digits = unscaled.to_string();
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    if scale <= 0 {
        out.push_str(&digits);
        for _ in 0..(-scale) {
            out.push('0');
        }
    } else {
        let scale_u = scale as usize;
        if scale_u < digits.len() {
            let split = digits.len() - scale_u;
            out.push_str(&digits[..split]);
            out.push('.');
            out.push_str(&digits[split..]);
        } else {
            out.push_str("0.");
            for _ in 0..(scale_u - digits.len()) {
                out.push('0');
            }
            out.push_str(&digits);
        }
    }
    out
}

/// Java `BigDecimal.toString()`: plain form when the
/// scale is zero, or positive with adjusted exponent
/// at least -6; scientific `d[.ddd]E±adjusted`
/// otherwise (negative scale always scientific).
/// For a zero unscaled value the adjusted exponent
/// is the negated scale.
fn big_decimal_to_string(unscaled: &BigUint, scale: i32, negative: bool) -> String {
    let zero = *unscaled == BigUint::from(0u32);
    let digits = unscaled.to_string();
    let adjusted: i32 = if zero {
        -scale
    } else {
        i32::try_from(digits.len()).unwrap_or(i32::MAX) - 1 - scale
    };
    let scientific = scale != 0 && (scale < 0 || adjusted < -6);
    if !scientific {
        return big_decimal_plain_string(unscaled, scale, negative);
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&digits[..1]);
    if digits.len() > 1 {
        out.push('.');
        out.push_str(&digits[1..]);
    }
    out.push('E');
    if adjusted >= 0 {
        out.push('+');
    }
    out.push_str(&adjusted.to_string());
    out
}

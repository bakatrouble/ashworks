// SPDX-License-Identifier: LGPL-3.0-or-later
//! Decimal128 literal encoding for the emitter: parse a
//! decimal literal core (suffix already stripped) into its
//! 16-byte IEEE 754 decimal128 pool representation.
//!
//! Mirrors Java ASC: literal text → `Decimal128(String)`
//! (big-decimal coefficient/scale) → `toIEEE`
//! (`Decimal128.java:416-523` in the FFDec/SDK decimal lib;
//! combination field and DPD units per `IEEERep.getRep`,
//! `Decimal128.java:283-317`). The DPD encode below is the
//! algorithmic inverse of Java's `BIN2DPD` table
//! (`DenselyPackedDecimal.java` in the same lib), verified
//! against that table on all 1000 values. Out-of-range inputs
//! Java would clamp/round (more than 34 significant digits,
//! adjusted exponent outside `[-6143, 6144]`) decline here
//! (`None`): the emitter reports a bad numeric literal
//! instead of silently rounding.

/// Exponent bias (`DECIMAL128_Bias`).
const BIAS: i64 = 6176;
/// Largest biased exponent the finite encoding carries
/// (`DECIMAL128_Ehigh`).
const E_HIGH: i64 = 12_287;

/// The literal core when `raw` carries the decimal `m` suffix
/// (never on hex literals; the scanner cannot produce those,
/// but the emitter stays defensive).
pub(super) fn decimal_core(raw: &str) -> Option<&str> {
    if raw.starts_with("0x") || raw.starts_with("0X") {
        return None;
    }
    raw.strip_suffix('m')
}

/// Strip the double `d` suffix (Java `ActionBlockEmitter`
/// suffix dispatch: `d` forces double, never on hex).
pub(super) fn strip_double_suffix(raw: &str) -> &str {
    if raw.starts_with("0x") || raw.starts_with("0X") {
        return raw;
    }
    raw.strip_suffix('d').unwrap_or(raw)
}

/// Forced kind of an integer literal suffix (`ActionBlockEmitter
/// .java:1733-1737`: `i` → int, `u` → uint; scanner gates them to
/// integer forms only).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IntForce {
    Int,
    Uint,
}

/// Strip a trailing `i`/`u` integer suffix, reporting the forced
/// kind. Hex digits never include `i`/`u`, so a trailing one is
/// always the suffix.
pub(super) fn strip_int_suffix(raw: &str) -> (&str, Option<IntForce>) {
    if let Some(core) = raw.strip_suffix('i') {
        (core, Some(IntForce::Int))
    } else if let Some(core) = raw.strip_suffix('u') {
        (core, Some(IntForce::Uint))
    } else {
        (raw, None)
    }
}

/// Forced-uint value of an unsigned magnitude: low 32 bits
/// (`DoubleNumberConstant.uintValue` launders through long then
/// wraps, `ActionBlockEmitter.java:1772-1778`).
#[allow(
    clippy::cast_possible_truncation,
    reason = "uint forcing keeps the low 32 bits by construction"
)]
pub(super) fn forced_uint(magnitude: u128) -> u32 {
    magnitude as u32
}

/// Forced-int value of an unsigned magnitude: wrap inside the
/// u32 range (`UintNumberConstant.intValue` `(int)val`), saturate
/// above it (`DoubleNumberConstant.intValue` `(int)val`).
pub(super) fn forced_int(magnitude: u128) -> i32 {
    if magnitude <= u128::from(u32::MAX) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "u32-range magnitudes wrap to i32 bits by construction"
        )]
        let wrapped = magnitude as u32 as i32;
        wrapped
    } else {
        i32::MAX
    }
}

/// Encode one decimal literal core to its IEEE-128 bytes.
/// `negative` folds a unary minus into the sign bit (zero
/// keeps its magnitude, becoming negative zero).
pub(super) fn rep_for(core: &str, negative: bool) -> Option<[u8; 16]> {
    let (mantissa, exp10) = match core.find(['e', 'E']) {
        Some(at) => (&core[..at], core[at + 1..].parse::<i64>().ok()?),
        None => (core, 0),
    };
    let (int_part, frac_part) = match mantissa.split_once('.') {
        Some((i, f)) => (i, f),
        None => (mantissa, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    if !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mut digits = String::with_capacity(int_part.len() + frac_part.len());
    digits.push_str(int_part);
    digits.push_str(frac_part);
    let scale = i64::try_from(frac_part.len()).ok()? - exp10;
    let coeff = digits.trim_start_matches('0');
    let coeff = if coeff.is_empty() { "0" } else { coeff };
    if coeff.len() > 34 {
        return None;
    }
    let unbiased = -scale;
    let biased = if coeff == "0" {
        // Java zero case: exponent clamped into range.
        (unbiased + BIAS).clamp(0, E_HIGH)
    } else {
        let adjusted = unbiased + (i64::try_from(coeff.len()).ok()? - 1);
        if !(-6143..=6144).contains(&adjusted) {
            return None;
        }
        let biased = unbiased + BIAS;
        if !(0..=E_HIGH).contains(&biased) {
            return None;
        }
        biased
    };
    let padded = format!("{coeff:0>34}");
    let top = u32::from(padded.as_bytes()[0] - b'0');
    let combo = if top < 8 {
        top | (((biased >> 9) & 0x18) as u32)
    } else {
        0x18 | ((((biased >> 12) & 0x3) as u32) << 1) | (top - 8)
    };
    let word0 = u128::from(combo) << 26 | (u128::try_from(biased & 0xfff).ok()? << 14);
    let mut trailing: u128 = 0;
    for unit_at in (0usize..33).step_by(3) {
        let start = 1 + unit_at;
        let unit: u32 = padded[start..start + 3].parse().ok()?;
        trailing = (trailing << 10) | u128::from(bcd_to_dpd(unit));
    }
    let mut value = (word0 << 96) | trailing;
    if negative {
        value |= 1u128 << 127;
    }
    Some(value.to_be_bytes())
}

/// One BCD triple (`0..=999`, hundreds/tens/ones) to its
/// 10-bit DPD declet: inverse of `bcd_to_dpd`'s decode cases
/// in the decompiler (marker bits `b3`/`b2`/`b1`, selector
/// pair `b6 b5`).
fn bcd_to_dpd(value: u32) -> u16 {
    let (d1, d2, d3) = (value / 100, (value / 10) % 10, value % 10);
    let (hi1, hi2, hi3) = (d1 >= 8, d2 >= 8, d3 >= 8);
    let low1 = (d3 & 1) as u16;
    match (hi1, hi2, hi3) {
        (false, false, false) => ((d1 << 7) | (d2 << 4) | d3) as u16,
        (false, false, true) => ((d1 << 7) | (d2 << 4) | 0b1000) as u16 | low1,
        (false, true, false) => {
            ((d1 << 7) | (((d3 >> 2) & 1) << 6) | (((d3 >> 1) & 1) << 5) | ((d2 & 1) << 4) | 0b1010)
                as u16
                | low1
        }
        (false, true, true) => ((d1 << 7) | (1 << 6) | ((d2 & 1) << 4) | 0b1110) as u16 | low1,
        (true, false, false) => {
            (((d3 >> 2) & 1) << 9 | ((d3 >> 1) & 1) << 8 | (d1 & 1) << 7 | d2 << 4 | 0b1100) as u16
                | low1
        }
        (true, false, true) => {
            (((d2 >> 2) & 1) << 9
                | ((d2 >> 1) & 1) << 8
                | (d1 & 1) << 7
                | (1 << 5)
                | ((d2 & 1) << 4)
                | 0b1110) as u16
                | low1
        }
        (true, true, false) => {
            (((d3 >> 2) & 1) << 9 | ((d3 >> 1) & 1) << 8 | (d1 & 1) << 7 | ((d2 & 1) << 4) | 0b1110)
                as u16
                | low1
        }
        (true, true, true) => {
            (((d1 & 1) << 7) | (1 << 6) | (1 << 5) | ((d2 & 1) << 4) | 0b1110) as u16 | low1
        }
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Java `BigInteger` helpers and the hard-case big loop
//! of `EcmaNumberToString` (EcmaNumberToString.java:601-693
//! cache/helpers; :505-589 big loop). `num_bigint::BigUint`
//! stands in for `java.math.BigInteger` (all values here
//! are non-negative). The Java `powerOf5Cache` becomes a
//! per-thread cache (the port's `ObjectType` precedent);
//! cached values are cloned like Java's immutable returns.

use std::cell::RefCell;
use std::cmp::Ordering;

use num_bigint::BigUint;

use super::{N_BITS_POWER_OF_5, POWERS_OF_5};
use crate::numconv::{wrap_i32_u32, wrap_i32_usize, wrap_u8_i32, wrap_usize_i32};

thread_local! {
    /// Java `powerOf5Cache` (EcmaNumberToString.java:601).
    static POWER_OF_5_CACHE: RefCell<Vec<Option<BigUint>>> = const { RefCell::new(Vec::new()) };
}

/// Java `bigPowerOf5` (EcmaNumberToString.java:609-649):
/// 5^power, recursively via 5^(p/2) * 5^(p-q).
#[must_use]
pub fn big_power_of_five(power: i32) -> BigUint {
    let power_u = wrap_usize_i32(power);
    POWER_OF_5_CACHE.with(|cache| {
        {
            let borrowed = cache.borrow();
            if let Some(Some(value)) = borrowed.get(power_u) {
                return value.clone();
            }
        }
        let value = if power < wrap_i32_usize(POWERS_OF_5.len()) {
            BigUint::from(POWERS_OF_5[power_u])
        } else {
            // 5^p = 5^q * 5^r with q = p/2, r = p-q.
            let q = power >> 1;
            let r = power - q;
            big_power_of_five(q) * big_power_of_five(r)
        };
        let mut borrowed = cache.borrow_mut();
        if borrowed.len() <= power_u {
            borrowed.resize_with(power_u + 1, || None);
        }
        borrowed[power_u] = Some(value.clone());
        value
    })
}

/// Java `multiplyPowerOf5And2`
/// (EcmaNumberToString.java:657-669).
#[must_use]
pub fn multiply_power_of_five_and_two(value: &BigUint, p5: i32, p2: i32) -> BigUint {
    let mut result = value.clone();
    if p5 != 0 {
        result *= big_power_of_five(p5);
    }
    if p2 != 0 {
        result = shift_big_integer_left(&result, p2);
    }
    result
}

/// Java `constructPowerOf5And2`
/// (EcmaNumberToString.java:678-692).
#[must_use]
pub fn construct_power_of_five_and_two(p5: i32, p2: i32) -> BigUint {
    let mut value = big_power_of_five(p5);
    if p2 != 0 {
        value = shift_big_integer_left(&value, p2);
    }
    value
}

/// Java `BigInteger.shiftLeft(n)` (negative n shifts right).
#[must_use]
pub fn shift_big_integer_left(value: &BigUint, n: i32) -> BigUint {
    if n >= 0 {
        value << (wrap_usize_i32(n))
    } else {
        value >> (wrap_usize_i32(-n))
    }
}

/// Java `BigInteger.intValue()` (low 32 bits, signed).
#[must_use]
pub fn big_int_value(value: &BigUint) -> i32 {
    let bytes = value.to_bytes_le();
    let mut low = [0u8; 4];
    for (slot, byte) in low.iter_mut().zip(bytes.iter()) {
        *slot = *byte;
    }
    i32::from_le_bytes(low)
}

/// Java `BigInteger.compareTo` result mapped to -1/0/1.
#[must_use]
pub fn compare_sign(ordering: Ordering) -> i64 {
    match ordering {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Outcome of the hard-case digit loop
/// (EcmaNumberToString.java:505-589 tails).
pub struct HardOutcome {
    /// Digit characters (`digits0[..ndigit]`).
    pub digits: Vec<u8>,
    /// Java `ndigit` -> `nDigits`.
    pub n_digits: usize,
    /// Java `decExponent + 1` -> `decimalExponent`.
    pub decimal_exponent: i32,
    /// Java `high` stopping flag.
    pub high: bool,
    /// Java `low` stopping flag.
    pub low: bool,
    /// Java `lowDigitDifference`.
    pub low_digit_difference: i64,
}

/// Arguments for [`hard_big_loop`].
pub struct HardBigLoopInputs {
    pub bits: u64,
    pub b5: i32,
    pub b2: i32,
    pub s5: i32,
    pub s2: i32,
    pub m5: i32,
    pub m2: i32,
    pub dec_exponent: i32,
}

/// Java hard case, `BigInteger` branch
/// (EcmaNumberToString.java:507-589). `bits` is the
/// already-right-shifted fraction bits; `b2`/`s2`/`m2`
/// have had `common2factor` removed and the `M2 < 0`
/// rescale applied by the caller (construction).
#[must_use]
pub fn hard_big_loop(args: &HardBigLoopInputs) -> HardOutcome {
    let HardBigLoopInputs {
        bits,
        b5,
        b2,
        s5,
        s2,
        m5,
        m2,
        mut dec_exponent,
    } = *args;
    let mut bval = multiply_power_of_five_and_two(&BigUint::from(bits), b5, b2);
    let mut sval = construct_power_of_five_and_two(s5, s2);
    let mut mval = construct_power_of_five_and_two(m5, m2);

    // Normalize so BigInteger division works better.
    let shift_bias = wrap_i32_u32(bits.leading_zeros()) - 4;
    bval = shift_big_integer_left(&bval, shift_bias);
    mval = shift_big_integer_left(&mval, shift_bias);
    sval = shift_big_integer_left(&sval, shift_bias);
    let ten_sval = &sval * 10u32;

    // Unrolled first iteration.
    let mut digits0 = vec![0u8; 32];
    let mut ndigit = 0usize;
    // Java BigInteger.divideAndRemainder (quotient + remainder).
    let quotient = &bval / &sval;
    let remainder = &bval % &sval;
    let mut q = big_int_value(&quotient);
    bval = &remainder * 10u32;
    mval *= 10u32;
    let mut low = bval < mval;
    let mut high = (&bval + &mval) > ten_sval;

    if q == 0 && !high {
        // Ignore leading zero.
        dec_exponent -= 1;
    } else {
        digits0[ndigit] = b'0' + wrap_u8_i32(q);
        ndigit += 1;
    }

    if !(-3..8).contains(&dec_exponent) {
        high = false;
        low = false;
    }

    while !low && !high {
        let quotient = &bval / &sval;
        let remainder = &bval % &sval;
        q = big_int_value(&quotient);
        bval = &remainder * 10u32;
        mval *= 10u32;
        low = bval < mval;
        high = (&bval + &mval) > ten_sval;

        if low && q == 0 {
            break;
        }
        digits0[ndigit] = b'0' + wrap_u8_i32(q);
        ndigit += 1;
    }

    let low_digit_difference = if high && low {
        bval = shift_big_integer_left(&bval, 1);
        compare_sign(bval.cmp(&ten_sval))
    } else {
        0
    };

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

/// Bits estimate for 5^p in the hard-case fit test
/// (EcmaNumberToString.java:469-473):
/// `nBitsPowerOf5[p]`, or `3p` past the table.
#[must_use]
pub fn n_bits_power_of_five(power5: i32) -> i32 {
    if power5 < wrap_i32_usize(N_BITS_POWER_OF_5.len()) {
        N_BITS_POWER_OF_5[wrap_usize_i32(power5)]
    } else {
        power5 * 3
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! NellyMoser bit allocation (Java `wc`/`getD`/
//! `NormalizedInt32`/`Factor`,
//! `nellymoser/CodecImpl.java:64-157,569-749`),
//! split from `nellymoser` for the layout gate.

use crate::numconv::{sat_i32, wrap_i16_i32, wrap_u32};

use super::nellymoser_tables::TABLE9;

/// Java `int` shift semantics (count masked to 5
/// bits, arithmetic right shift) for the `wc`
/// bit-allocation port, where Java wraps silently.
fn shl(value: i32, count: i32) -> i32 {
    value.wrapping_shl(wrap_u32(count))
}

fn shr(value: i32, count: i32) -> i32 {
    value.wrapping_shr(wrap_u32(count))
}

/// Java `NormalizedInt32` (`CodecImpl.java:64-99`).
fn normalized_int32(val: i32) -> (i32, i32) {
    if val == 0 {
        return (0, 31);
    }
    if val >= (1 << 30) {
        return (0, 0);
    }
    let mut v = val;
    let mut s: i32 = 0;
    if v > 0 {
        loop {
            v = shl(v, 1);
            s += 1;
            if v >= (1 << 30) {
                break;
            }
        }
    } else {
        // Java `1 << 31` is `Integer.MIN_VALUE`.
        let floor_plus = i32::MIN.wrapping_add(1 << 30);
        loop {
            v = shl(v, 1);
            s += 1;
            if v <= floor_plus {
                break;
            }
        }
    }
    (v, s)
}

/// Java `Factor` (`CodecImpl.java:101-157`):
/// returns `(value, shift)`.
fn factor(val: i32) -> (i32, i32) {
    if val == 124 {
        // Common case optimization.
        return (4228, 19);
    }
    if val == 0 {
        return (0, 0);
    }
    // Java: `sign = ((~val >>> 31) << 1) - 1`.
    let sign: i32 = if val >= 0 { 1 } else { -1 };
    let mut abs = val.wrapping_mul(sign);
    let mut scale: i32 = -1;
    while abs & (1 << 15) == 0 {
        abs = shl(abs, 1);
        scale += 1;
    }
    abs = shr(abs, 1);
    let shift = 27 - scale;
    let table_idx = usize::try_from(shr(abs.wrapping_sub(0x3e00), 10))
        .unwrap_or(0)
        .min(31);
    let table_val = TABLE9[table_idx];
    let mut tmp = abs.wrapping_mul(table_val);
    tmp = (1i32 << 30).wrapping_sub(tmp);
    tmp = tmp.wrapping_add(1 << 14);
    tmp = shr(tmp, 15);
    tmp = tmp.wrapping_mul(table_val);
    tmp = tmp.wrapping_add(1 << 14);
    tmp = shr(tmp, 15);
    let tmp2 = tmp;
    tmp = tmp.wrapping_mul(abs);
    tmp = (1i32 << 29).wrapping_sub(tmp);
    tmp = tmp.wrapping_add(1 << 14);
    tmp = shr(tmp, 15);
    tmp = tmp.wrapping_mul(tmp2);
    tmp = tmp.wrapping_add(1 << 13);
    tmp = tmp.wrapping_mul(sign);
    if tmp > 32767 && sign == 1 {
        tmp = 32767;
    } else if tmp < -32768 && sign == -1 {
        tmp = -32768;
    }
    (tmp, shift)
}

/// Java `getD` (`CodecImpl.java:730-749`).
fn get_d(input: &[i16; 124], scale: i32, len: usize, upper_bound: i32, base: i32) -> i32 {
    let mut d: i32 = 0;
    if len == 0 {
        return d;
    }
    let var_1 = shl(1, scale - 1);
    for &sample in &input[..len] {
        let mut var_2 = i32::from(sample).wrapping_sub(base);
        if var_2 < 0 {
            var_2 = 0;
        } else {
            var_2 = shr(var_2.wrapping_add(var_1), scale);
        }
        d = d.wrapping_add(var_2.min(upper_bound));
    }
    d
}

/// `wc` setup (`CodecImpl.java:571-600`): scale the
/// band gains into `i16` working values. Returns
/// the scaled input, the raw scale, and the
/// `Factor` pair.
fn prepare_scaled(input: &[f32; 124], len: usize) -> ([i16; 124], i32, i32, i32) {
    let mut max_input = 0.0f32;
    for &v in input.iter().take(len) {
        if v > max_input {
            max_input = v;
        }
    }
    let (_, scale0) = normalized_int32(sat_i32(f64::from(max_input)));
    let raw_scale = scale0 - 16;
    let mut scaled_input = [0i16; 124];
    if raw_scale < 0 {
        for (slot, &v) in scaled_input[..len].iter_mut().zip(&input[..len]) {
            *slot = wrap_i16_i32(shr(sat_i32(f64::from(v)), -raw_scale));
        }
    } else {
        for (slot, &v) in scaled_input[..len].iter_mut().zip(&input[..len]) {
            *slot = wrap_i16_i32(shl(sat_i32(f64::from(v)), raw_scale));
        }
    }
    let factor_pair = factor(i32::try_from(len).unwrap_or(0));
    for slot in &mut scaled_input[..len] {
        *slot = wrap_i16_i32(shr(i32::from(*slot).wrapping_mul(3), 2));
    }
    (scaled_input, raw_scale, factor_pair.0, factor_pair.1)
}

/// Shared `wc` walk state (Java `wc` locals:
/// the adjusted scale plus the factor pair).
#[derive(Clone, Copy)]
struct WcWalk {
    scale: i32,
    len: usize,
    total_bits: i32,
    factor_value: i32,
    factor_shift: i32,
}

/// `wc` initial base (`CodecImpl.java:602-623`):
/// returns the walk state plus `(base, bits_used)`.
fn initial_base(
    scaled_input: &[i16; 124],
    raw_scale: i32,
    len: usize,
    total_bits: i32,
    factor_value: i32,
    factor_shift: i32,
) -> (WcWalk, i32, i32) {
    let scale = raw_scale.wrapping_add(11);
    let sum: i32 = scaled_input[..len]
        .iter()
        .fold(0i32, |acc, &v| acc.wrapping_add(i32::from(v)));
    let adjusted = sum
        .wrapping_sub(shl(total_bits, scale))
        .wrapping_sub(shl(total_bits, scale));
    let (_, normalized_scale) = normalized_int32(adjusted);
    let mut base = shr(shr(adjusted, 16).wrapping_mul(factor_value), 15);
    let shift = 31 - factor_shift - normalized_scale;
    if shift >= 0 {
        base = shl(base, shift);
    } else {
        base = shr(base, -shift);
    }
    let bits_used = get_d(scaled_input, scale, len, 6, base);
    let walk = WcWalk {
        scale,
        len,
        total_bits,
        factor_value,
        factor_shift,
    };
    (walk, base, bits_used)
}

/// `wc` base revision (`CodecImpl.java:625-700`):
/// walks the base until the bit count matches or
/// the revision budget runs out.
fn revise_base(
    scaled_input: &[i16; 124],
    walk: &WcWalk,
    mut scaled_input_base: i32,
    mut bits_used: i32,
) -> (i32, i32) {
    let WcWalk {
        scale,
        len,
        total_bits,
        factor_value,
        factor_shift,
    } = *walk;
    if bits_used == total_bits {
        return (scaled_input_base, bits_used);
    }
    let mut diff = bits_used.wrapping_sub(total_bits);
    let mut diff_scale: i32 = 0;
    if diff <= 0 {
        loop {
            diff_scale += 1;
            diff = shl(diff, 1);
            if diff < -16384 {
                break;
            }
        }
    } else {
        loop {
            diff_scale += 1;
            diff = shl(diff, 1);
            if diff >= 16384 {
                break;
            }
        }
    }
    let mut base_delta = shr(diff.wrapping_mul(factor_value), 15);
    diff_scale = scale - (factor_shift + diff_scale - 15);
    if diff_scale >= 0 {
        base_delta = shl(base_delta, diff_scale);
    } else {
        base_delta = shr(base_delta, -diff_scale);
    }
    let mut num_revisions = 1;
    let mut last_bits_used: i32;
    let mut last_scaled_input_base: i32;
    loop {
        last_bits_used = bits_used;
        last_scaled_input_base = scaled_input_base;
        scaled_input_base = scaled_input_base.wrapping_add(base_delta);
        bits_used = get_d(scaled_input, scale, len, 6, scaled_input_base);
        num_revisions += 1;
        if num_revisions > 19 {
            break;
        }
        if (bits_used.wrapping_sub(total_bits))
            .wrapping_mul(last_bits_used.wrapping_sub(total_bits))
            <= 0
        {
            break;
        }
    }
    if bits_used != total_bits {
        let mut scaled_input_base_1;
        let mut bits_used_1;
        let mut bits_used_2;
        if bits_used > total_bits {
            scaled_input_base_1 = scaled_input_base;
            scaled_input_base = last_scaled_input_base;
            bits_used_1 = bits_used;
            bits_used_2 = last_bits_used;
        } else {
            scaled_input_base_1 = last_scaled_input_base;
            bits_used_1 = last_bits_used;
            bits_used_2 = bits_used;
        }
        while bits_used != total_bits && num_revisions < 20 {
            let avg = shr(scaled_input_base.wrapping_add(scaled_input_base_1), 1);
            bits_used = get_d(scaled_input, scale, len, 6, avg);
            num_revisions += 1;
            if bits_used > total_bits {
                scaled_input_base_1 = avg;
                bits_used_1 = bits_used;
            } else {
                scaled_input_base = avg;
                bits_used_2 = bits_used;
            }
        }
        let dev_1 = (bits_used_1 - total_bits).abs();
        let dev_2 = (bits_used_2 - total_bits).abs();
        if dev_1 < dev_2 {
            scaled_input_base = scaled_input_base_1;
            bits_used = bits_used_1;
        } else {
            bits_used = bits_used_2;
        }
    }
    (scaled_input_base, bits_used)
}

/// Java `wc` (`CodecImpl.java:569-728`): packed
/// sizes per band entry plus leftover bit count.
pub(crate) fn wc(
    input: &[f32; 124],
    len: usize,
    total_bits: i32,
    packed_sizes: &mut [i32; 124],
) -> i32 {
    let (scaled_input, raw_scale, factor_value, factor_shift) = prepare_scaled(input, len);
    let (walk, base, bits_used) = initial_base(
        &scaled_input,
        raw_scale,
        len,
        total_bits,
        factor_value,
        factor_shift,
    );
    let (scaled_input_base, mut bits_used) = revise_base(&scaled_input, &walk, base, bits_used);
    let scale = walk.scale;
    for i in 0..len {
        let mut tmp = i32::from(scaled_input[i]).wrapping_sub(scaled_input_base);
        if tmp >= 0 {
            tmp = shr(tmp.wrapping_add(shl(1, scale - 1)), scale);
        } else {
            tmp = 0;
        }
        packed_sizes[i] = tmp.min(6);
    }
    if bits_used > total_bits {
        let mut i = 0usize;
        let mut bit_count: i32 = 0;
        while bit_count < total_bits {
            bit_count += packed_sizes[i];
            i += 1;
        }
        bit_count -= packed_sizes[i - 1];
        packed_sizes[i - 1] = total_bits - bit_count;
        bits_used = total_bits;
        packed_sizes[i..len].fill(0);
    }
    total_bits - bits_used
}

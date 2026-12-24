// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of the NellyMoser decode path: Java
//! `NellyMoserDecoder.java:37-65` driving
//! `lt.dkd.nellymoser.CodecImpl.decode`
//! (`nellymoser/CodecImpl.java:232-302`) plus its
//! transforms (`iTransfm`/`auxceps`/`HarXfm`,
//! `:304-530`) and bit allocation (`wc`/`getD`,
//! `:569-749`). Encode-only helpers are not ported.
//!
//! Format deviation: Java picks the sign of
//! zero-bit bands with `Math.random()` per band
//! (`CodecImpl.java:277-282`), so FFDec output is
//! nondeterministic there; this port uses a fixed
//! LCG stream instead (same 1/4 negative rate).

use crate::numconv::{narrow_f32, sat_i32, wrap_u32_u64};

use super::nellymoser_alloc::wc;
use super::nellymoser_tables::{BAND_BOUND, GAIN_BIT, NellyTables, TABLE1, TABLE2, TABLE3};

/// Block length in bytes (Java `NELLY_BLOCK_LEN`).
pub const BLOCK_LEN: usize = 64;
/// Samples per block (Java `NELLY_SAMPLES`).
pub const SAMPLES_PER_BLOCK: usize = 256;

/// Java `BitStream.pop` (`CodecImpl.java:47-61`).
struct BitStream {
    byte_offset: usize,
    bit_offset: u32,
}

impl BitStream {
    fn new() -> Self {
        Self {
            byte_offset: 0,
            bit_offset: 0,
        }
    }

    fn pop(&mut self, len: u32, buf: &[u8]) -> u32 {
        if len == 0 {
            return 0;
        }
        let byte = buf.get(self.byte_offset).copied().unwrap_or(0);
        let mut val = u32::from(byte) >> self.bit_offset;
        let bits_read = 8 - self.bit_offset;
        if len >= bits_read {
            self.byte_offset += 1;
            if len > bits_read {
                let next = buf.get(self.byte_offset).copied().unwrap_or(0);
                val |= u32::from(next) << bits_read;
            }
        }
        self.bit_offset = (self.bit_offset + len) & 7;
        val & ((1u32 << len) - 1)
    }
}

/// Stateful NellyMoser block decoder (Java
/// `NellyMoserDecoder` + `CodecImpl.decode`).
pub struct NellyDecoder {
    state: [f32; 64],
    tables: NellyTables,
    rng: u64,
}

impl NellyDecoder {
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: [0.0; 64],
            tables: NellyTables::compute(),
            rng: 0x2545_F491_4F6C_DD1D,
        }
    }

    /// Deterministic stand-in for Java
    /// `Math.random()` sign choice (`CodecImpl.java:277-282`).
    fn random_negative(&mut self) -> bool {
        self.rng = self
            .rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let rnd = wrap_u32_u64(self.rng >> 32);
        rnd < (1u32 << 30) + (1u32 << 14)
    }

    /// Decode one 64-byte block into 256 mono
    /// samples (`CodecImpl.decode`, `:232-302`).
    pub fn decode_block(&mut self, input: &[u8]) -> [f32; SAMPLES_PER_BLOCK] {
        let mut bs = BitStream::new();
        let mut var_808 = [0.0f32; 128];
        let mut var_608 = [0.0f32; 124];
        let mut var_418 = [0.0f32; 124];

        let unpacked_byte = bs.pop(GAIN_BIT[0], input);
        var_808[0] = TABLE1[usize::try_from(unpacked_byte).unwrap_or(0).min(63)];
        for i in 1..23 {
            let unpacked_byte = bs.pop(GAIN_BIT[i], input);
            let idx = usize::try_from(unpacked_byte).unwrap_or(0).min(31);
            var_808[i] = var_808[i - 1] + TABLE2[idx];
        }
        for i in 0..23 {
            let pow = narrow_f32((2.0f64).powf(f64::from(var_808[i]) * (0.5 * 0.000_976_562_5)));
            for bound in BAND_BOUND[i]..BAND_BOUND[i + 1] {
                var_418[bound] = var_808[i];
                var_608[bound] = pow;
            }
        }
        let mut packed_byte_sizes = [0i32; 124];
        let leftover = wc(&var_418, 124, 198, &mut packed_byte_sizes);

        let mut out = [0.0f32; SAMPLES_PER_BLOCK];
        for out_off in [0usize, 128] {
            for i in 0..124 {
                let packed_size = packed_byte_sizes[i];
                let mut val = var_608[i];
                if packed_size > 0 {
                    let pow2 = 1usize << packed_size;
                    let unpacked_byte = bs.pop(u32::try_from(packed_size).unwrap_or(0), input);
                    let idx = (pow2 - 1 + unpacked_byte as usize).min(127);
                    val *= narrow_f32(TABLE3[idx]);
                } else if self.random_negative() {
                    val *= narrow_f32(-0.707_099_974);
                } else {
                    val *= narrow_f32(0.707_099_974);
                }
                var_808[i] = val;
            }
            var_808[124..128].fill(0.0);
            let mut remaining = leftover;
            while remaining > 0 {
                if remaining > 8 {
                    bs.pop(8, input);
                    remaining -= 8;
                } else {
                    bs.pop(u32::try_from(remaining).unwrap_or(0), input);
                    break;
                }
            }
            self.i_transfm(&var_808, &mut out, out_off);
        }
        out
    }

    /// Java `iTransfm` (`CodecImpl.java:304-343`).
    fn i_transfm(
        &mut self,
        input: &[f32; 128],
        out: &mut [f32; SAMPLES_PER_BLOCK],
        out_off: usize,
    ) {
        self.auxceps(input, out, out_off);
        for i in 0..32usize {
            let j = 63 - i;
            let x = 64 + i;
            let y = 127 - i;
            let state_i = f64::from(self.state[i]);
            let state_j = f64::from(self.state[j]);
            let out_x = f64::from(out[out_off + x]);
            let out_y = f64::from(out[out_off + y]);
            self.state[i] = -out[out_off + j];
            self.state[j] = -out[out_off + i];
            out[out_off + i] = narrow_f32(
                state_i * f64::from(self.tables.table7[y])
                    + out_x * f64::from(self.tables.table7[i]),
            );
            out[out_off + j] = narrow_f32(
                state_j * f64::from(self.tables.table7[x])
                    + out_y * f64::from(self.tables.table7[j]),
            );
            out[out_off + x] = narrow_f32(
                f64::from(self.tables.table7[x]) * -out_y
                    + f64::from(self.tables.table7[j]) * state_j,
            );
            out[out_off + y] = narrow_f32(
                f64::from(self.tables.table7[y]) * -out_x
                    + f64::from(self.tables.table7[i]) * state_i,
            );
        }
    }

    /// Java `auxceps` with len 128 (`CodecImpl.java:381-430`).
    fn auxceps(&self, input: &[f32; 128], out: &mut [f32; SAMPLES_PER_BLOCK], out_off: usize) {
        let t4 = &self.tables.table4;
        let t5 = &self.tables.table5;
        let t6 = &self.tables.table6;
        for i in 0..32usize {
            let i2 = i << 1;
            let j = 127 - i2;
            let k = j - 1;
            let in_i2 = f64::from(input[i2]);
            let in_i2_1 = f64::from(input[i2 + 1]);
            let in_j = f64::from(input[j]);
            let in_k = f64::from(input[k]);
            out[out_off + i2] = narrow_f32(f64::from(t4[i]) * in_i2 - f64::from(t6[i]) * in_j);
            out[out_off + i2 + 1] = narrow_f32(in_j * f64::from(t4[i]) + in_i2 * f64::from(t6[i]));
            out[out_off + k] =
                narrow_f32(f64::from(t4[63 - i]) * in_k - f64::from(t6[63 - i]) * in_i2_1);
            out[out_off + j] =
                narrow_f32(in_i2_1 * f64::from(t4[63 - i]) + in_k * f64::from(t6[63 - i]));
        }
        self.har_xfm(out, out_off);
        let last_out = out[out_off + 127];
        let pre_last_out = out[out_off + 126];
        out[out_off] *= t5[0];
        out[out_off + 127] = out[out_off + 1] * -t5[0];
        out[out_off + 126] = t5[63] * out[out_off + 126] + t5[1] * last_out;
        out[out_off + 1] = pre_last_out * t5[1] - last_out * t5[63];
        let mut i_out: i32 = 125;
        let mut i_tbl: i32 = 63;
        let mut j: i32 = 3;
        for _ in 1..32 {
            let (io, jj) = (
                usize::try_from(i_out).unwrap_or(0),
                usize::try_from(j).unwrap_or(0),
            );
            let old_a = f64::from(out[out_off + io]);
            let old_b = f64::from(out[out_off + io - 1]);
            let old_c = f64::from(out[out_off + jj]);
            let old_d = f64::from(out[out_off + jj - 1]);
            let t = |idx: i32| f64::from(t5[usize::try_from(idx).unwrap_or(0).min(63)]);
            out[out_off + jj - 1] = narrow_f32(t(i_tbl) * old_c + t((j - 1) >> 1) * old_d);
            out[out_off + jj] = narrow_f32(old_b * t((j + 1) >> 1) - old_a * t(i_tbl - 1));
            out[out_off + io] = narrow_f32(old_d * t(i_tbl) - old_c * t((j - 1) >> 1));
            out[out_off + io - 1] = narrow_f32(t((j + 1) >> 1) * old_a + t(i_tbl - 1) * old_b);
            i_tbl -= 1;
            i_out -= 2;
            j += 2;
        }
    }

    /// Java `HarXfm` with half-len log2 6 (`CodecImpl.java:432-505`).
    fn har_xfm(&self, data: &mut [f32; SAMPLES_PER_BLOCK], data_off: usize) {
        let half_len = 64usize;
        har_xfm_bit_reverse(data, data_off, half_len);
        let mut pos = 0usize;
        for _ in 0..(half_len >> 1) {
            let j0 = data[data_off + pos];
            let j1 = data[data_off + pos + 1];
            let j2 = data[data_off + pos + 2];
            let j3 = data[data_off + pos + 3];
            data[data_off + pos] = j0 + j2;
            data[data_off + pos + 1] = j1 + j3;
            data[data_off + pos + 2] = j0 - j2;
            data[data_off + pos + 3] = j1 - j3;
            pos += 4;
        }
        pos = 0;
        for _ in 0..(half_len >> 2) {
            let v: [f32; 8] = core::array::from_fn(|m| data[data_off + pos + m]);
            data[data_off + pos] = v[0] + v[4];
            data[data_off + pos + 1] = v[1] + v[5];
            data[data_off + pos + 2] = v[2] + v[6];
            data[data_off + pos + 3] = v[3] - v[6];
            data[data_off + pos + 4] = v[0] - v[4];
            data[data_off + pos + 5] = v[1] - v[5];
            data[data_off + pos + 6] = v[2] - v[7];
            data[data_off + pos + 7] = v[3] + v[6];
            pos += 8;
        }
        let t10 = &self.tables.table10;
        let mut tbl_i: i32 = 0;
        let mut span_x: i32 = i32::try_from(half_len >> 3).unwrap_or(0);
        let mut tbl_step: i32 = 64;
        let mut block_z: i32 = 4;
        let mut idx1 = 6 - 2i32;
        while idx1 > 0 {
            let mut jj: i32 = 0;
            let mut idx2 = span_x;
            while idx2 != 0 {
                let mut idx3 = block_z >> 1;
                while idx3 > 0 {
                    let pos_k = jj + (block_z << 1);
                    let (jj_u, k_u, i_u) = (
                        usize::try_from(jj).unwrap_or(0),
                        usize::try_from(pos_k).unwrap_or(0),
                        usize::try_from(tbl_i).unwrap_or(0),
                    );
                    let j0 = f64::from(data[data_off + jj_u]);
                    let j1 = f64::from(data[data_off + jj_u + 1]);
                    let k0 = f64::from(data[data_off + k_u]);
                    let k1 = f64::from(data[data_off + k_u + 1]);
                    let t_hi = f64::from(t10[(128 - i_u).min(128)]);
                    let t_lo = f64::from(t10[i_u.min(128)]);
                    data[data_off + k_u] = narrow_f32(j0 - (k0 * t_hi + k1 * t_lo));
                    data[data_off + jj_u] = narrow_f32(j0 + (k0 * t_hi + k1 * t_lo));
                    data[data_off + k_u + 1] = narrow_f32(j1 + (k0 * t_lo - k1 * t_hi));
                    data[data_off + jj_u + 1] = narrow_f32(j1 - (k0 * t_lo - k1 * t_hi));
                    jj += 2;
                    tbl_i += tbl_step;
                    idx3 -= 1;
                }
                let mut idx4 = block_z >> 1;
                while idx4 > 0 {
                    let pos_k = jj + (block_z << 1);
                    let (jj_u, k_u, i_u) = (
                        usize::try_from(jj).unwrap_or(0),
                        usize::try_from(pos_k).unwrap_or(0),
                        usize::try_from(tbl_i).unwrap_or(0).min(128),
                    );
                    let j0 = f64::from(data[data_off + jj_u]);
                    let j1 = f64::from(data[data_off + jj_u + 1]);
                    let k0 = f64::from(data[data_off + k_u]);
                    let k1 = f64::from(data[data_off + k_u + 1]);
                    let t_hi = f64::from(t10[128 - i_u]);
                    let t_lo = f64::from(t10[i_u]);
                    data[data_off + k_u] = narrow_f32(j0 + (k0 * t_hi - k1 * t_lo));
                    data[data_off + jj_u] = narrow_f32(j0 - (k0 * t_hi - k1 * t_lo));
                    data[data_off + k_u + 1] = narrow_f32(j1 + (k1 * t_hi + k0 * t_lo));
                    data[data_off + jj_u + 1] = narrow_f32(j1 - (k1 * t_hi + k0 * t_lo));
                    jj += 2;
                    tbl_i -= tbl_step;
                    idx4 -= 1;
                }
                idx2 -= 1;
            }
            idx1 -= 1;
            block_z <<= 1;
            tbl_step >>= 1;
            span_x >>= 1;
        }
    }
}

impl Default for NellyDecoder {
    fn default() -> Self {
        Self::new()
    }
}

/// Java `HarXfmHelper` (`CodecImpl.java:507-530`):
/// bit-reversal permutation of the segment.
fn har_xfm_bit_reverse(data: &mut [f32; SAMPLES_PER_BLOCK], data_off: usize, half_len: usize) {
    let len = i32::try_from(half_len << 1).unwrap_or(0);
    let mut j: i32 = 1;
    let mut i: i32 = 1;
    while i < len {
        if i < j {
            let (iu, ju) = (
                usize::try_from(i).unwrap_or(0),
                usize::try_from(j).unwrap_or(0),
            );
            data.swap(data_off + iu, data_off + ju);
            data.swap(data_off + iu - 1, data_off + ju - 1);
        }
        let mut x: i32 = i32::try_from(half_len).unwrap_or(0);
        while x > 1 && x < j {
            j -= x;
            x >>= 1;
        }
        j += x;
        i += 2;
    }
}

/// Decode a whole NellyMoser payload: 64-byte blocks
/// to signed 16-bit little-endian mono PCM (Java
/// `NellyMoserDecoder.decode`, `:42-64`). Trailing
/// partial blocks are dropped (Java integer-divides
/// the block count).
#[must_use]
pub fn decode_nellymoser(data: &[u8]) -> Vec<u8> {
    let mut decoder = NellyDecoder::new();
    let mut out = Vec::new();
    for block in data.as_chunks::<BLOCK_LEN>().0 {
        let samples = decoder.decode_block(block);
        for sample in samples {
            // Java narrowing cast `(short) audioD[i]`
            // (NellyMoserDecoder.java:54): truncates
            // toward zero and saturates.
            let clamped = sat_i32(f64::from(sample)).clamp(-32768, 32767);
            out.extend_from_slice(&i16::try_from(clamped).unwrap_or(0).to_le_bytes());
        }
    }
    out
}

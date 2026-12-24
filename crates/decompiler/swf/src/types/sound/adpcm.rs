// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `AdpcmDecoder.java`
//! (`flash/types/sound/AdpcmDecoder.java:31-290`): SWF
//! ADPCM blocks decode to little-endian signed 16-bit
//! PCM (interleaved when stereo).

/// Index adjustment tables (Java
/// `AdpcmDecoder.java:33-47`), indexed by delta code.
const INDEX_ADJUST_2BIT: [i32; 4] = [-1, 2, -1, 2];
const INDEX_ADJUST_3BIT: [i32; 8] = [-1, -1, 2, 4, -1, -1, 2, 4];
const INDEX_ADJUST_4BIT: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];
const INDEX_ADJUST_5BIT: [i32; 32] = [
    -1, -1, -1, -1, -1, -1, -1, -1, 1, 2, 4, 6, 8, 10, 13, 16, -1, -1, -1, -1, -1, -1, -1, -1, 1,
    2, 4, 6, 8, 10, 13, 16,
];

/// Step size table (Java `AdpcmDecoder.java:49-58`).
const STEP_SIZE_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// MSB-first bit reader over one sound payload
/// (Java `SWFInputStream.readUB/readSB`).
struct BitReader<'a> {
    data: &'a [u8],
    /// Absolute bit position.
    pos_bits: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos_bits: 0 }
    }

    fn available_bits(&self) -> usize {
        self.data.len() * 8 - self.pos_bits
    }

    fn read_ub(&mut self, count: usize) -> Option<u32> {
        if self.available_bits() < count {
            return None;
        }
        let mut value: u32 = 0;
        for _ in 0..count {
            let byte = self.data[self.pos_bits / 8];
            let bit = u32::from((byte >> (7 - self.pos_bits % 8)) & 1);
            value = (value << 1) | bit;
            self.pos_bits += 1;
        }
        Some(value)
    }

    fn read_sb(&mut self, count: usize) -> Option<i32> {
        let value = self.read_ub(count)?;
        let sign_bit = 1 << (count - 1);
        Some(if value & sign_bit != 0 {
            i32::try_from(value).ok()? - (1 << count)
        } else {
            i32::try_from(value).ok()?
        })
    }
}

/// Per-channel decoder state (Java `AdpcmState`).
struct AdpcmState {
    index: i32,
    sample: i32,
}

impl AdpcmState {
    fn advance(&mut self, difference: i32, index_adjust: i32) -> i32 {
        self.sample = (self.sample + difference).clamp(-32768, 32767);
        self.index = (self.index + index_adjust).clamp(0, 88);
        self.sample
    }
}

fn step(state: &AdpcmState) -> i32 {
    STEP_SIZE_TABLE[usize::try_from(state.index).unwrap_or(0).min(88)]
}

/// Java `decode2bit` (`AdpcmDecoder.java:75-103`).
fn decode_2bit(delta_code: u32, state: &mut AdpcmState) -> i32 {
    let step = step(state);
    let mut difference = step >> 1;
    if delta_code & 1 == 1 {
        difference += step;
    }
    if delta_code & 2 == 2 {
        difference = -difference;
    }
    let adjust = INDEX_ADJUST_2BIT[usize::try_from(delta_code).unwrap_or(0) & 3];
    state.advance(difference, adjust)
}

/// Java `decode3bit` (`AdpcmDecoder.java:105-136`).
fn decode_3bit(delta_code: u32, state: &mut AdpcmState) -> i32 {
    let step = step(state);
    let mut difference = step >> 2;
    if delta_code & 1 == 1 {
        difference += step >> 1;
    }
    if delta_code & 2 == 2 {
        difference += step;
    }
    if delta_code & 4 == 4 {
        difference = -difference;
    }
    let adjust = INDEX_ADJUST_3BIT[usize::try_from(delta_code).unwrap_or(0) & 7];
    state.advance(difference, adjust)
}

/// Java `decode4bit` (`AdpcmDecoder.java:138-172`).
fn decode_4bit(delta_code: u32, state: &mut AdpcmState) -> i32 {
    let step = step(state);
    let mut difference = step >> 3;
    if delta_code & 1 == 1 {
        difference += step >> 2;
    }
    if delta_code & 2 == 2 {
        difference += step >> 1;
    }
    if delta_code & 4 == 4 {
        difference += step;
    }
    if delta_code & 8 == 8 {
        difference = -difference;
    }
    let adjust = INDEX_ADJUST_4BIT[usize::try_from(delta_code).unwrap_or(0) & 15];
    state.advance(difference, adjust)
}

/// Java `decode5bit` (`AdpcmDecoder.java:174-212`).
fn decode_5bit(delta_code: u32, state: &mut AdpcmState) -> i32 {
    let step = step(state);
    let mut difference = step >> 4;
    if delta_code & 1 == 1 {
        difference += step >> 3;
    }
    if delta_code & 2 == 2 {
        difference += step >> 2;
    }
    if delta_code & 4 == 4 {
        difference += step >> 1;
    }
    if delta_code & 8 == 8 {
        difference += step;
    }
    if delta_code & 16 == 16 {
        difference = -difference;
    }
    let adjust = INDEX_ADJUST_5BIT[usize::try_from(delta_code).unwrap_or(0) & 31];
    state.advance(difference, adjust)
}

fn decode_code(bits_per_code: usize, code: u32, state: &mut AdpcmState) -> i32 {
    match bits_per_code {
        2 => decode_2bit(code, state),
        3 => decode_3bit(code, state),
        4 => decode_4bit(code, state),
        _ => decode_5bit(code, state),
    }
}

fn push_sample(out: &mut Vec<u8>, sample: i32) {
    let clamped = sample.clamp(i32::from(i16::MIN), i32::from(i16::MAX));
    out.extend_from_slice(&i16::try_from(clamped).unwrap_or(0).to_le_bytes());
}

/// Decode one ADPCM sound payload to signed 16-bit
/// little-endian PCM (Java `AdpcmDecoder.decode`,
/// `AdpcmDecoder.java:214-290`). Incomplete trailing
/// data yields the samples decoded so far (Java
/// catches end-of-stream and keeps prior output).
#[must_use]
pub fn decode_adpcm(data: &[u8], stereo: bool) -> Vec<u8> {
    let mut reader = BitReader::new(data);
    let mut out = Vec::new();
    // Java do/while: a fresh header follows whenever
    // bytes remain after a segment.
    loop {
        let Some(code_size) = reader.read_ub(2) else {
            return out;
        };
        let bits_per_code = (code_size + 2) as usize;
        if stereo {
            let (Some(sample_l), Some(index_l), Some(sample_r), Some(index_r)) = (
                reader.read_sb(16),
                reader.read_ub(6).map(|v| i32::try_from(v).unwrap_or(0)),
                reader.read_sb(16),
                reader.read_ub(6).map(|v| i32::try_from(v).unwrap_or(0)),
            ) else {
                return out;
            };
            let mut state_l = AdpcmState {
                index: index_l,
                sample: sample_l,
            };
            let mut state_r = AdpcmState {
                index: index_r,
                sample: sample_r,
            };
            for _ in 1..=4095 {
                if reader.available_bits() < bits_per_code * 2 {
                    break;
                }
                let (Some(code_l), Some(code_r)) =
                    (reader.read_ub(bits_per_code), reader.read_ub(bits_per_code))
                else {
                    break;
                };
                let val_l = decode_code(bits_per_code, code_l, &mut state_l);
                let val_r = decode_code(bits_per_code, code_r, &mut state_r);
                push_sample(&mut out, val_l);
                push_sample(&mut out, val_r);
            }
        } else {
            let (Some(sample), Some(index)) = (
                reader.read_sb(16),
                reader.read_ub(6).map(|v| i32::try_from(v).unwrap_or(0)),
            ) else {
                return out;
            };
            let mut state = AdpcmState { index, sample };
            for _ in 1..=4095 {
                if reader.available_bits() < bits_per_code {
                    break;
                }
                let Some(code) = reader.read_ub(bits_per_code) else {
                    break;
                };
                let val = decode_code(bits_per_code, code, &mut state);
                push_sample(&mut out, val);
            }
        }
        if reader.data.len() * 8 <= reader.pos_bits {
            return out;
        }
    }
}

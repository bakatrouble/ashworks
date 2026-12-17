// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.harman`
//! (Harman AIR SWF/binary-data encryption), with
//! the AES primitive in `aes` (FIPS-197).

pub mod aes;
pub mod harman_binary_data_encrypt;
pub mod harman_swf_encrypt;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Harman global key material (Java
/// `GLOBAL_KEY`; upstream "Internation" typo
/// preserved).
pub(crate) const GLOBAL_KEY: &str =
    "Adobe AIR SDK (c) 2021 HARMAN Internation Industries Incorporated";

/// Little-endian u32 unpack (Java `unpack`).
pub(crate) fn unpack(data: &[u8], start: usize) -> u32 {
    u32::from_le_bytes([
        data[start],
        data[start + 1],
        data[start + 2],
        data[start + 3],
    ])
}

/// Little-endian u32 pack (Java `pack`).
pub(crate) fn pack(value: u32) -> [u8; 4] {
    value.to_le_bytes()
}

/// Random bytes (Java `SecureRandom`; the port
/// uses a time-seeded xorshift — encrypted
/// output is randomized either way).
pub(crate) fn random_bytes(length: usize) -> Vec<u8> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let count = COUNTER.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
    let mut state = nanos ^ count.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ 0xa076_1d64_78bd_642f;
    if state == 0 {
        state = 0x9e37_79b9_7f4a_7c15;
    }
    let mut result = Vec::with_capacity(length);
    for _ in 0..length {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let next = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
        result.push(u8::try_from(next >> 56).unwrap_or(0xff));
    }
    result
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.helpers.MD5Crypt`
//! (passlib-style `$1$` md5-crypt).
//!
//! The MD5 primitive is implemented here from
//! RFC 1321 (no new dependency); the crypt
//! assembly mirrors the Java statement order.
//! `generateSalt` uses a time-seeded xorshift
//! (Java `java.util.Random` seeded by nanoTime):
//! salts are random either way.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const SALT_CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890";
const HASH64_CHARS: &[u8] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// MD5-crypt magic (Java `MAGIC`).
pub const MAGIC: &str = "$1$";
/// Apache MD5-crypt magic (Java `MAGIC_APACHE`).
pub const MAGIC_APACHE: &str = "$apr1$";

/// Checks a password against a `$1$`/`$apr1$`
/// hash (Java `checkPassword`).
#[must_use]
pub fn check_password(password: &str, hash: &str) -> bool {
    let magic = if hash.starts_with(MAGIC) {
        MAGIC
    } else if hash.starts_with(MAGIC_APACHE) {
        MAGIC_APACHE
    } else {
        return false;
    };
    let checksum = &hash[magic.len()..];
    let salt = match checksum.find('$') {
        Some(idx) => &checksum[..idx],
        None => "",
    };
    hash == crypt_with_salt_magic(password, salt, magic)
}

/// Generates a random salt (Java `generateSalt`).
#[must_use]
pub fn generate_salt(length: usize) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let count = COUNTER.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
    let mut state = nanos ^ count.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ 0xa076_1d64_78bd_642f;
    if state == 0 {
        state = 0x9e37_79b9_7f4a_7c15;
    }
    let mut result = String::with_capacity(length);
    for _ in 0..length {
        // xorshift64*
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let next = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
        let salt_mod = u64::try_from(SALT_CHARS.len()).unwrap_or(62);
        let idx = usize::try_from(next % salt_mod).unwrap_or(0);
        result.push(char::from(SALT_CHARS[idx]));
    }
    result
}

/// `crypt(password, randomSalt, $apr1$)` (Java
/// `cryptApache(password, saltLength)`).
#[must_use]
pub fn crypt_apache_random(password: &str, salt_length: usize) -> String {
    crypt_with_salt_magic(password, &generate_salt(salt_length), MAGIC_APACHE)
}

/// `crypt(password, salt, $apr1$)` (Java
/// `cryptApache(password, salt)`).
#[must_use]
pub fn crypt_apache_with_salt(password: &str, salt: &str) -> String {
    crypt_with_salt_magic(password, salt, MAGIC_APACHE)
}

/// `crypt(password, randomSalt, magic)` (Java
/// `crypt(password, saltLength, magic)`).
#[must_use]
pub fn crypt_random_salt(password: &str, salt_length: usize, magic: &str) -> String {
    crypt_with_salt_magic(password, &generate_salt(salt_length), magic)
}

/// `crypt(password, randomSalt, $1$)` (Java
/// `crypt(password, saltLength)`).
#[must_use]
pub fn crypt_random_salt_default(password: &str, salt_length: usize) -> String {
    crypt_with_salt_magic(password, &generate_salt(salt_length), MAGIC)
}

/// `crypt(password, salt, $1$)` (Java
/// `crypt(password, salt)`).
#[must_use]
pub fn crypt_with_salt(password: &str, salt: &str) -> String {
    crypt_with_salt_magic(password, salt, MAGIC)
}

/// Strips a magic prefix and truncates to 8 chars
/// (Java `crypt` prologue).
fn normalized_salt<'a>(salt_in: &'a str, magic: &str) -> &'a str {
    let salt = salt_in.strip_prefix(magic).unwrap_or(salt_in);
    if salt.chars().count() > 8 {
        // Byte index just past the 8th char.
        let cut = salt.char_indices().nth(8).map_or(salt.len(), |(i, _)| i);
        &salt[..cut]
    } else {
        salt
    }
}

/// Digest A assembly (Java digest A block).
fn digest_a(
    password_bytes: &[u8],
    const_bytes: &[u8],
    salt_bytes: &[u8],
    digest_b: &[u8; 16],
) -> [u8; 16] {
    let mut a_input: Vec<u8> = Vec::new();
    a_input.extend_from_slice(password_bytes);
    a_input.extend_from_slice(const_bytes);
    a_input.extend_from_slice(salt_bytes);
    // For each block of 16 bytes in the password, add digest B.
    let mut pos = password_bytes.len();
    while pos > 0 {
        if pos >= 16 {
            a_input.extend_from_slice(digest_b);
        } else {
            a_input.extend_from_slice(&digest_b[..pos]);
        }
        // Java `i -= 16` on int goes negative and ends the loop.
        pos = pos.saturating_sub(16);
    }
    // For each bit of the password length (LSB first): even bit
    // adds the first password byte, odd bit adds a NUL byte.
    let mut bits = password_bytes.len();
    while bits > 0 {
        if bits & 1 == 0 {
            a_input.push(password_bytes[0]);
        } else {
            a_input.push(0);
        }
        bits >>= 1;
    }
    md5_digest(&a_input)
}

/// The 1000 md5-crypt rounds (Java round loop).
fn run_rounds(password_bytes: &[u8], salt_bytes: &[u8], initial: [u8; 16]) -> [u8; 16] {
    let mut round_result = initial;
    for round in 0..1000_i32 {
        let mut c_input: Vec<u8> = Vec::new();
        if round % 2 == 1 {
            c_input.extend_from_slice(password_bytes);
        }
        if round % 2 == 0 {
            // round_result starts as digest A (Java round 0 case).
            c_input.extend_from_slice(&round_result);
        }
        if round % 3 != 0 {
            c_input.extend_from_slice(salt_bytes);
        }
        if round % 7 != 0 {
            c_input.extend_from_slice(password_bytes);
        }
        if round % 2 == 0 {
            c_input.extend_from_slice(password_bytes);
        }
        if round % 2 == 1 {
            c_input.extend_from_slice(&round_result);
        }
        round_result = md5_digest(&c_input);
    }
    round_result
}

/// Transposes the final digest and hash64-encodes it
/// (Java transpose + encode block).
fn transpose_and_encode(round_result: &[u8; 16]) -> String {
    let order = [12, 6, 0, 13, 7, 1, 14, 8, 2, 15, 9, 3, 5, 10, 4, 11];
    let mut transposed = [0_u8; 16];
    for (dst, src) in transposed.iter_mut().zip(order.iter()) {
        *dst = round_result[*src];
    }
    let mut result = String::new();
    let mut dst_char_rem: i32 = 22;
    let mut src_byte_pos = 0_usize;
    while src_byte_pos < transposed.len() {
        let mut value: u64 = u64::from(transposed[src_byte_pos]);
        if src_byte_pos + 1 < transposed.len() {
            value |= u64::from(transposed[src_byte_pos + 1]) << 8;
        }
        if src_byte_pos + 2 < transposed.len() {
            value |= u64::from(transposed[src_byte_pos + 2]) << 16;
        }
        let chars_now = if dst_char_rem >= 4 { 4 } else { dst_char_rem };
        for _ in 0..chars_now.max(0) {
            let idx = usize::try_from(value & 0x3f).unwrap_or(0);
            result.push(char::from(HASH64_CHARS[idx]));
            value >>= 6;
        }
        src_byte_pos += 3;
        dst_char_rem -= 4;
    }
    result
}

/// Core md5-crypt (Java private
/// `crypt(password, salt, magic)`).
#[must_use]
pub fn crypt_with_salt_magic(password: &str, salt_in: &str, magic: &str) -> String {
    let salt = normalized_salt(salt_in, magic);
    let password_bytes = password.as_bytes();
    let salt_bytes = salt.as_bytes();

    // Digest B: MD5(password + salt + password).
    let mut b_input = Vec::with_capacity(password_bytes.len() * 2 + salt_bytes.len());
    b_input.extend_from_slice(password_bytes);
    b_input.extend_from_slice(salt_bytes);
    b_input.extend_from_slice(password_bytes);
    let digest_b = md5_digest(&b_input);

    let start = digest_a(password_bytes, magic.as_bytes(), salt_bytes, &digest_b);
    let round_result = run_rounds(password_bytes, salt_bytes, start);

    let mut result = String::new();
    result.push_str(magic);
    result.push_str(salt);
    result.push('$');
    result.push_str(&transpose_and_encode(&round_result));
    result
}

/// MD5 digest (RFC 1321).
fn md5_digest(input: &[u8]) -> [u8; 16] {
    let bit_len = u64::try_from(input.len())
        .unwrap_or(u64::MAX)
        .wrapping_mul(8);
    let mut padded = Vec::with_capacity(input.len() + 72);
    padded.extend_from_slice(input);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    let mut state: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for chunk in padded.as_chunks::<64>().0 {
        md5_compress(&mut state, chunk);
    }

    let mut out = [0_u8; 16];
    out[0..4].copy_from_slice(&state[0].to_le_bytes());
    out[4..8].copy_from_slice(&state[1].to_le_bytes());
    out[8..12].copy_from_slice(&state[2].to_le_bytes());
    out[12..16].copy_from_slice(&state[3].to_le_bytes());
    out
}

/// One MD5 compression round over a 64-byte chunk.
#[expect(
    clippy::too_many_lines,
    reason = "the RFC 1321 shift/K tables dominate the line count"
)]
fn md5_compress(state: &mut [u32; 4], chunk: &[u8]) {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    // K[i] = floor(abs(sin(i + 1)) * 2^32) (RFC 1321 section 3.4).
    const K: [u32; 64] = [
        0xd76a_a478,
        0xe8c7_b756,
        0x2420_70db,
        0xc1bd_ceee,
        0xf57c_0faf,
        0x4787_c62a,
        0xa830_4613,
        0xfd46_9501,
        0x6980_98d8,
        0x8b44_f7af,
        0xffff_5bb1,
        0x895c_d7be,
        0x6b90_1122,
        0xfd98_7193,
        0xa679_438e,
        0x49b4_0821,
        0xf61e_2562,
        0xc040_b340,
        0x265e_5a51,
        0xe9b6_c7aa,
        0xd62f_105d,
        0x0244_1453,
        0xd8a1_e681,
        0xe7d3_fbc8,
        0x21e1_cde6,
        0xc337_07d6,
        0xf4d5_0d87,
        0x455a_14ed,
        0xa9e3_e905,
        0xfcef_a3f8,
        0x676f_02d9,
        0x8d2a_4c8a,
        0xfffa_3942,
        0x8771_f681,
        0x6d9d_6122,
        0xfde5_380c,
        0xa4be_ea44,
        0x4bde_cfa9,
        0xf6bb_4b60,
        0xbebf_bc70,
        0x289b_7ec6,
        0xeaa1_27fa,
        0xd4ef_3085,
        0x0488_1d05,
        0xd9d4_d039,
        0xe6db_99e5,
        0x1fa2_7cf8,
        0xc4ac_5665,
        0xf429_2244,
        0x432a_ff97,
        0xab94_23a7,
        0xfc93_a039,
        0x655b_59c3,
        0x8f0c_cc92,
        0xffef_f47d,
        0x8584_5dd1,
        0x6fa8_7e4f,
        0xfe2c_e6e0,
        0xa301_4314,
        0x4e08_11a1,
        0xf753_7e82,
        0xbd3a_f235,
        0x2ad7_d2bb,
        0xeb86_d391,
    ];

    let mut words = [0_u32; 16];
    for (index, word) in words.iter_mut().enumerate() {
        let base = index * 4;
        *word = u32::from_le_bytes([
            chunk[base],
            chunk[base + 1],
            chunk[base + 2],
            chunk[base + 3],
        ]);
    }
    let (mut aa, mut bb, mut cc, mut dd) = (state[0], state[1], state[2], state[3]);
    for round in 0..64_usize {
        let (func, word_index) = match round {
            0..16 => ((bb & cc) | (!bb & dd), round),
            16..32 => ((dd & bb) | (!dd & cc), (5 * round + 1) % 16),
            32..48 => (bb ^ cc ^ dd, (3 * round + 5) % 16),
            _ => (cc ^ (bb | !dd), (7 * round) % 16),
        };
        let tmp = aa
            .wrapping_add(func)
            .wrapping_add(K[round])
            .wrapping_add(words[word_index]);
        aa = dd;
        dd = cc;
        cc = bb;
        bb = bb.wrapping_add(tmp.rotate_left(SHIFTS[round]));
    }
    state[0] = state[0].wrapping_add(aa);
    state[1] = state[1].wrapping_add(bb);
    state[2] = state[2].wrapping_add(cc);
    state[3] = state[3].wrapping_add(dd);
}

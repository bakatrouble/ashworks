// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.harman.HarmanBinaryDataEncrypt`
//! (Java `null` returns port as `None`).
//!
//! Documented deviations: an empty custom key
//! returns `None` (Java throws
//! `ArithmeticException` on `i % 0`); random
//! material comes from the shared time-seeded
//! xorshift instead of `SecureRandom`.

use super::aes::{AesCipher, cbc_decrypt, cbc_encrypt};
use super::{GLOBAL_KEY, pack, random_bytes, unpack};

/// Custom 16-byte key from a password string
/// (Java prologue: chars cycle, low byte kept).
fn custom_key(key: &str) -> Option<[u8; 16]> {
    let chars: Vec<char> = key.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let mut result = [0_u8; 16];
    for (index, byte) in result.iter_mut().enumerate() {
        let ch = chars[index % chars.len()];
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (byte) cast keeps the low byte of the char"
        )]
        let value = ch as u32 & 0xff;
        *byte = u8::try_from(value).unwrap_or(0);
    }
    Some(result)
}

/// Adds/subtracts a 4-byte word (Java
/// `addBytes` with multiplier +/-1).
fn add_bytes(to_change: &mut [u8], offset: usize, data: &[u8], multiplier: i32) {
    for i in 0..4 {
        if multiplier > 0 {
            to_change[offset + i] = to_change[offset + i].wrapping_add(data[i]);
        } else {
            to_change[offset + i] = to_change[offset + i].wrapping_sub(data[i]);
        }
    }
}

/// IV derivation (Java `getIv`).
fn get_iv(hash_bytes: [u8; 4], random1: u32, random2: u32) -> [u8; 16] {
    let mut iv = [0_u8; 16];
    let offset: usize = hash_bytes.iter().map(|b| usize::from(*b)).sum();
    let offset2 = offset % GLOBAL_KEY.len();
    let mut hash_string = String::new();
    hash_string.push_str(&GLOBAL_KEY[offset2..]);
    hash_string.push_str(&GLOBAL_KEY[..offset2]);
    hash_string.push_str(" EncryptSWF ");
    hash_string.push_str(&offset.to_string());

    let mut hash_code_string: u64 = 0;
    for byte in hash_string.as_bytes() {
        hash_code_string = hash_code_string
            .wrapping_mul(31)
            .wrapping_add(u64::from(*byte));
    }
    let hash_code_u32 = u32::try_from(hash_code_string & 0xffff_ffff).unwrap_or(u32::MAX);
    iv[..4].copy_from_slice(&pack(hash_code_u32));
    iv[4..8].copy_from_slice(&hash_bytes);
    let hash_sum = unpack(&hash_bytes, 0).wrapping_add(hash_code_u32);
    iv[8..12].copy_from_slice(&pack(random1 ^ hash_sum));
    iv[12..16].copy_from_slice(&pack(random2 ^ hash_sum));
    iv
}

/// Encrypts binary data (Java `encrypt`).
#[must_use]
pub fn encrypt(data: &[u8], key: Option<&str>) -> Option<Vec<u8>> {
    let custom = match key {
        Some(k) => Some(custom_key(k)?),
        None => None,
    };
    let data_len = u32::try_from(data.len()).ok()?;
    let encrypted_data_len = (data_len + 0x1f) & !0x1f;
    let encrypted_data_len = usize::try_from(encrypted_data_len).ok()?;
    let result_len = 32_u32.checked_add(encrypted_data_len.try_into().ok()?)?;

    let hash_bytes_vec = random_bytes(4);
    let hash_bytes: [u8; 4] = hash_bytes_vec.get(..4)?.try_into().ok()?;
    let random1_bytes = random_bytes(4);
    let random2_bytes = random_bytes(4);
    let mut key_bytes = random_bytes(16);
    let random1 = unpack(&random1_bytes, 0);
    let random2 = unpack(&random2_bytes, 0);

    let iv = get_iv(hash_bytes, random1, random2);
    let cipher = AesCipher::new(custom.as_ref().map_or(&key_bytes[..], |k| &k[..]))?;

    let mut data_padded = random_bytes(encrypted_data_len);
    data_padded[..data.len()].copy_from_slice(data);
    cbc_encrypt(&cipher, &iv, &mut data_padded);

    let hash = unpack(&hash_bytes, 0);
    let mut result = vec![0_u8; usize::try_from(result_len).ok()?];
    result[..4].copy_from_slice(&pack(result_len ^ hash));
    result[4..8].copy_from_slice(&pack(data_len ^ random1));
    result[8..12].copy_from_slice(&random1_bytes);
    result[12..16].copy_from_slice(&random2_bytes);

    add_bytes(&mut key_bytes, 0, &random2_bytes, 1);
    add_bytes(&mut key_bytes, 4, &random2_bytes, -1);
    add_bytes(&mut key_bytes, 8, &random2_bytes, 1);
    add_bytes(&mut key_bytes, 12, &random2_bytes, -1);

    result[16..32].copy_from_slice(&key_bytes);
    result[32..].copy_from_slice(&data_padded);
    Some(result)
}

/// Decrypts binary data (Java `decrypt`).
#[must_use]
pub fn decrypt(data: &[u8], key: Option<&str>) -> Option<Vec<u8>> {
    if data.len() < 32 {
        return None;
    }
    let custom = match key {
        Some(k) => Some(custom_key(k)?),
        None => None,
    };

    let encrypted_len_xor_hash = unpack(data, 0);
    let decrypted_len_xor_random1 = unpack(data, 4);
    let random1 = unpack(data, 8);
    let random2 = unpack(data, 12);
    let random2_bytes: [u8; 4] = data.get(12..16)?.try_into().ok()?;
    let mut key_bytes: [u8; 16] = data.get(16..32)?.try_into().ok()?;
    let encrypted_bytes = data.get(32..)?;

    let decrypted_len = decrypted_len_xor_random1 ^ random1;
    let hash = u32::try_from(data.len()).ok()? ^ encrypted_len_xor_hash;
    let hash_bytes = pack(hash);

    add_bytes(&mut key_bytes, 0, &random2_bytes, -1);
    add_bytes(&mut key_bytes, 4, &random2_bytes, 1);
    add_bytes(&mut key_bytes, 8, &random2_bytes, -1);
    add_bytes(&mut key_bytes, 12, &random2_bytes, 1);

    if encrypted_bytes.len() % 16 != 0 {
        return None;
    }
    let iv = get_iv(hash_bytes, random1, random2);
    let cipher = AesCipher::new(custom.as_ref().map_or(&key_bytes[..], |k| &k[..]))?;
    let mut decrypted = encrypted_bytes.to_vec();
    cbc_decrypt(&cipher, &iv, &mut decrypted);

    let target = usize::try_from(decrypted_len).ok()?;
    if target > decrypted.len() {
        return None;
    }
    decrypted.truncate(target);
    Some(decrypted)
}

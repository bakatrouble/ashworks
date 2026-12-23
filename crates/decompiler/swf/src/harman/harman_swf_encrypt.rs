// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.harman.HarmanSwfEncrypt`
//! (whole-file `byte[]` forms; Java stream forms
//! adapt to slices — documented deviation).
//!
//! Java encrypts with `AES/CBC/PKCS5Padding` but
//! writes only the caller-padded prefix; the
//! port encrypts the padded input with
//! `NoPadding`, which yields identical bytes.

use super::aes::{AesCipher, cbc_decrypt, cbc_encrypt};
use super::{GLOBAL_KEY, pack, random_bytes, unpack};

/// Byte sum (Java `sum`).
fn sum(data: &[u8]) -> i32 {
    let mut total: i32 = 0;
    for byte in data {
        total += i32::from(*byte);
    }
    total
}

/// Key derivation (Java `getkey`).
fn getkey(data: &[u8]) -> u32 {
    let dsum = sum(data);
    let key_len = i64::try_from(GLOBAL_KEY.len()).unwrap_or(66);
    let dmod = usize::try_from(i64::from(dsum) % key_len).unwrap_or(0);
    let mut key_string = String::new();
    key_string.push_str(&GLOBAL_KEY[dmod..]);
    key_string.push_str(&GLOBAL_KEY[..dmod]);
    key_string.push_str(" EncryptSWF ");
    key_string.push_str(&dsum.to_string());

    let mut ret: u64 = 0;
    for ch in key_string.chars() {
        ret = ret.wrapping_mul(31).wrapping_add(u64::from(ch as u32));
    }
    u32::try_from(ret & 0xffff_ffff).unwrap_or(u32::MAX)
}

/// Assembles the CBC IV (Java encrypt/decrypt
/// shared block).
fn build_iv(header: [u8; 8], encrypted_length_bytes: [u8; 4], key: u32) -> [u8; 16] {
    let mut iv = [0_u8; 16];
    iv[..8].copy_from_slice(&header);
    iv[8..12].copy_from_slice(&encrypted_length_bytes);
    iv[12..16].copy_from_slice(&pack(key));
    for (iv_byte, key_byte) in iv.iter_mut().zip(GLOBAL_KEY.as_bytes().iter()) {
        *iv_byte ^= *key_byte;
    }
    iv
}

/// Encrypts a whole SWF file image (Java
/// `encrypt(byte[])`); `None` when the input
/// has no 8-byte header (Java `readFully`
/// failure).
#[must_use]
pub fn encrypt(data: &[u8]) -> Option<Vec<u8>> {
    let header: [u8; 8] = data.get(..8)?.try_into().ok()?;
    encrypt_payload(header, &data[8..])
}

/// Encrypts the payload after an 8-byte header,
/// lowercasing `header[0]` in the output (Java
/// `encrypt(is, header)`).
#[must_use]
pub fn encrypt_payload(mut header: [u8; 8], payload: &[u8]) -> Option<Vec<u8>> {
    let key = getkey(&header);
    let decrypted_length = u32::try_from(payload.len()).ok()?;
    let encrypted_length = decrypted_length ^ key;
    let encrypted_length_bytes = pack(encrypted_length);
    let padded_length = (decrypted_length + 0x1f) & !0x1f;
    let padded_length = usize::try_from(padded_length).ok()?;

    let mut data_padded = vec![0_u8; padded_length];
    data_padded[..payload.len()].copy_from_slice(payload);

    let iv = build_iv(header, encrypted_length_bytes, key);
    let aes_key = random_bytes(32);
    let cipher = AesCipher::new(&aes_key)?;
    cbc_encrypt(&cipher, &iv, &mut data_padded);

    header[0] = header[0].wrapping_add(32); // to lowercase

    let mut result: Vec<u8> = Vec::new();
    result.extend_from_slice(&header);
    result.extend_from_slice(&encrypted_length_bytes);
    result.extend_from_slice(&data_padded);

    for i in (0..32).step_by(4) {
        let mut value = unpack(&aes_key, i);
        if i & 4 == 4 {
            value = value.wrapping_add(key);
        } else {
            value = value.wrapping_sub(key);
        }
        result.extend_from_slice(&pack(value));
    }
    Some(result)
}

/// Decrypts a whole SWF file image (Java
/// `decrypt(byte[])`); `None` on any failure
/// (Java throws; `SWF` wraps it as the
/// decryption-problem message).
#[must_use]
pub fn decrypt(data: &[u8]) -> Option<Vec<u8>> {
    let mut header: [u8; 8] = data.get(..8)?.try_into().ok()?;
    let decrypted = decrypt_payload(&mut header, &data[8..])?;
    let mut result: Vec<u8> = Vec::new();
    result.extend_from_slice(&header);
    result.extend_from_slice(&decrypted);
    Some(result)
}

/// Decrypts the payload after an 8-byte header,
/// uppercasing `header[0]` (Java
/// `decrypt(is, header)`).
#[must_use]
pub fn decrypt_payload(header: &mut [u8; 8], payload: &[u8]) -> Option<Vec<u8>> {
    header[0] = header[0].wrapping_sub(32); // to uppercase
    let key = getkey(header);

    let encrypted_length_bytes: [u8; 4] = payload.get(..4)?.try_into().ok()?;
    let encrypted_length = unpack(&encrypted_length_bytes, 0);
    let decrypted_length = encrypted_length ^ key;
    let padded_length = (decrypted_length + 0x1f) & !0x1f;
    let padded_length = usize::try_from(padded_length).ok()?;

    let iv = build_iv(*header, encrypted_length_bytes, key);

    let data_start: usize = 4;
    let data_end = data_start.checked_add(padded_length)?;
    let key_start = data_end;
    let key_end = key_start.checked_add(32)?;
    let encrypted_data = payload.get(data_start..data_end)?;
    let aes_key_data = payload.get(key_start..key_end)?;

    let mut aes_key = [0_u8; 32];
    for i in (0..32).step_by(4) {
        let mut value = unpack(aes_key_data, i);
        if i & 4 == 4 {
            value = value.wrapping_sub(key);
        } else {
            value = value.wrapping_add(key);
        }
        aes_key[i..i + 4].copy_from_slice(&pack(value));
    }

    let cipher = AesCipher::new(&aes_key)?;
    let mut decrypted_data = encrypted_data.to_vec();
    cbc_decrypt(&cipher, &iv, &mut decrypted_data);

    // Java Arrays.copyOfRange zero-pads when the
    // declared length overruns the block data.
    let target = usize::try_from(decrypted_length).ok()?;
    decrypted_data.resize(target, 0);
    Some(decrypted_data)
}

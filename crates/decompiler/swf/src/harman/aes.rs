// SPDX-License-Identifier: LGPL-3.0-or-later
//! AES block cipher (FIPS-197) for the Harman
//! codecs (Java `javax.crypto` AES/CBC).
//!
//! The S-box is generated algorithmically
//! (GF(2^8) inverse + affine transform) instead
//! of a transcribed table. Keys of 16/24/32
//! bytes (AES-128/192/256) are accepted; other
//! lengths return `None` (Java
//! `InvalidKeyException`).

/// GF(2^8) multiply with the AES polynomial
/// x^8 + x^4 + x^3 + x + 1 (0x11b).
fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut result: u8 = 0;
    while b != 0 {
        if b & 1 != 0 {
            result ^= a;
        }
        let carry = a & 0x80;
        a <<= 1;
        if carry != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
    }
    result
}

/// GF(2^8) inverse (0 maps to 0, per FIPS-197).
fn gf_inv(a: u8) -> u8 {
    if a == 0 {
        return 0;
    }
    // a^254 by square-and-multiply.
    let mut result: u8 = 1;
    let mut base = a;
    let mut exp: u32 = 254;
    while exp != 0 {
        if exp & 1 != 0 {
            result = gf_mul(result, base);
        }
        base = gf_mul(base, base);
        exp >>= 1;
    }
    result
}

/// S-box affine transform over the GF inverse.
fn sbox_value(x: u8) -> u8 {
    let inv = gf_inv(x);
    inv ^ inv.rotate_left(1) ^ inv.rotate_left(2) ^ inv.rotate_left(3) ^ inv.rotate_left(4) ^ 0x63
}

fn build_sboxes() -> ([u8; 256], [u8; 256]) {
    let mut sbox = [0_u8; 256];
    let mut inv_sbox = [0_u8; 256];
    for (value, entry) in sbox.iter_mut().enumerate() {
        let byte = u8::try_from(value).unwrap_or(u8::MAX);
        *entry = sbox_value(byte);
        inv_sbox[usize::from(*entry)] = byte;
    }
    (sbox, inv_sbox)
}

/// AES cipher with expanded round keys.
pub struct AesCipher {
    round_keys: Vec<[u8; 16]>,
    sbox: [u8; 256],
    inv_sbox: [u8; 256],
}

impl AesCipher {
    /// Builds a cipher for a 16/24/32-byte key
    /// (`None` for other lengths).
    #[must_use]
    pub fn new(key: &[u8]) -> Option<Self> {
        let nk = match key.len() {
            16 => 4,
            24 => 6,
            32 => 8,
            _ => return None,
        };
        let (sbox, inv_sbox) = build_sboxes();
        let rounds = nk + 6;
        let mut words: Vec<[u8; 4]> = Vec::with_capacity(4 * (rounds + 1));
        for chunk in key.as_chunks::<4>().0 {
            words.push([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        let mut rcon: u8 = 1;
        for i in nk..4 * (rounds + 1) {
            let mut temp = words[i - 1];
            if i % nk == 0 {
                temp = [
                    sbox[usize::from(temp[1])] ^ rcon,
                    sbox[usize::from(temp[2])],
                    sbox[usize::from(temp[3])],
                    sbox[usize::from(temp[0])],
                ];
                rcon = gf_mul(rcon, 2);
            } else if nk > 6 && i % nk == 4 {
                temp = [
                    sbox[usize::from(temp[0])],
                    sbox[usize::from(temp[1])],
                    sbox[usize::from(temp[2])],
                    sbox[usize::from(temp[3])],
                ];
            }
            let prev = words[i - nk];
            words.push([
                prev[0] ^ temp[0],
                prev[1] ^ temp[1],
                prev[2] ^ temp[2],
                prev[3] ^ temp[3],
            ]);
        }
        let mut round_keys = Vec::with_capacity(rounds + 1);
        for round in 0..=rounds {
            let mut round_key = [0_u8; 16];
            for (col, word) in words[round * 4..round * 4 + 4].iter().enumerate() {
                round_key[col * 4..col * 4 + 4].copy_from_slice(word);
            }
            round_keys.push(round_key);
        }
        Some(Self {
            round_keys,
            sbox,
            inv_sbox,
        })
    }

    fn add_round_key(&self, state: &mut [u8; 16], round: usize) {
        for (byte, key_byte) in state.iter_mut().zip(self.round_keys[round].iter()) {
            *byte ^= *key_byte;
        }
    }

    /// Encrypts one 16-byte block in place.
    pub fn encrypt_block(&self, block: &mut [u8; 16]) {
        let rounds = self.round_keys.len() - 1;
        self.add_round_key(block, 0);
        for round in 1..rounds {
            for byte in block.iter_mut() {
                *byte = self.sbox[usize::from(*byte)];
            }
            shift_rows(block);
            mix_columns(block);
            self.add_round_key(block, round);
        }
        for byte in block.iter_mut() {
            *byte = self.sbox[usize::from(*byte)];
        }
        shift_rows(block);
        self.add_round_key(block, rounds);
    }

    /// Decrypts one 16-byte block in place.
    pub fn decrypt_block(&self, block: &mut [u8; 16]) {
        let rounds = self.round_keys.len() - 1;
        self.add_round_key(block, rounds);
        for round in (1..rounds).rev() {
            inv_shift_rows(block);
            for byte in block.iter_mut() {
                *byte = self.inv_sbox[usize::from(*byte)];
            }
            self.add_round_key(block, round);
            inv_mix_columns(block);
        }
        inv_shift_rows(block);
        for byte in block.iter_mut() {
            *byte = self.inv_sbox[usize::from(*byte)];
        }
        self.add_round_key(block, 0);
    }
}

/// Row `r` rotates left by `r` (FIPS-197
/// ShiftRows; state index = row + 4 * column).
fn shift_rows(state: &mut [u8; 16]) {
    let old = *state;
    for row in 0..4 {
        for col in 0..4 {
            state[row + 4 * col] = old[row + 4 * ((col + row) % 4)];
        }
    }
}

/// Inverse ShiftRows (rows rotate right).
fn inv_shift_rows(state: &mut [u8; 16]) {
    let old = *state;
    for row in 0..4 {
        for col in 0..4 {
            state[row + 4 * col] = old[row + 4 * ((col + 4 - row) % 4)];
        }
    }
}

/// MixColumns (matrix 2,3,1,1 per column).
fn mix_columns(state: &mut [u8; 16]) {
    for col in 0..4 {
        let base = col * 4;
        let (a, b, c, d) = (
            state[base],
            state[base + 1],
            state[base + 2],
            state[base + 3],
        );
        state[base] = gf_mul(a, 2) ^ gf_mul(b, 3) ^ c ^ d;
        state[base + 1] = a ^ gf_mul(b, 2) ^ gf_mul(c, 3) ^ d;
        state[base + 2] = a ^ b ^ gf_mul(c, 2) ^ gf_mul(d, 3);
        state[base + 3] = gf_mul(a, 3) ^ b ^ c ^ gf_mul(d, 2);
    }
}

/// InvMixColumns (matrix 14,11,13,9 per column).
fn inv_mix_columns(state: &mut [u8; 16]) {
    for col in 0..4 {
        let base = col * 4;
        let (a, b, c, d) = (
            state[base],
            state[base + 1],
            state[base + 2],
            state[base + 3],
        );
        state[base] = gf_mul(a, 14) ^ gf_mul(b, 11) ^ gf_mul(c, 13) ^ gf_mul(d, 9);
        state[base + 1] = gf_mul(a, 9) ^ gf_mul(b, 14) ^ gf_mul(c, 11) ^ gf_mul(d, 13);
        state[base + 2] = gf_mul(a, 13) ^ gf_mul(b, 9) ^ gf_mul(c, 14) ^ gf_mul(d, 11);
        state[base + 3] = gf_mul(a, 11) ^ gf_mul(b, 13) ^ gf_mul(c, 9) ^ gf_mul(d, 14);
    }
}

/// CBC encrypts `data` in place (length must be
/// a multiple of 16; Java `AES/CBC/NoPadding`
/// over the caller-padded input).
pub fn cbc_encrypt(cipher: &AesCipher, iv: &[u8; 16], data: &mut [u8]) {
    let mut previous = *iv;
    for chunk in data.as_chunks_mut::<16>().0 {
        let mut block: [u8; 16] = *chunk;
        for (byte, prev) in block.iter_mut().zip(previous.iter()) {
            *byte ^= *prev;
        }
        cipher.encrypt_block(&mut block);
        *chunk = block;
        previous = block;
    }
}

/// CBC decrypts `data` in place (see
/// `cbc_encrypt`).
pub fn cbc_decrypt(cipher: &AesCipher, iv: &[u8; 16], data: &mut [u8]) {
    let mut previous = *iv;
    for chunk in data.as_chunks_mut::<16>().0 {
        let mut block: [u8; 16] = *chunk;
        let saved = block;
        cipher.decrypt_block(&mut block);
        for (byte, prev) in block.iter_mut().zip(previous.iter()) {
            *byte ^= *prev;
        }
        *chunk = block;
        previous = saved;
    }
}

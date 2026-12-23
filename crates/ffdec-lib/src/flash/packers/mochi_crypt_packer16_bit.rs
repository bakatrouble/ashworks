// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.packers.MochiCryptPacker16Bit`
//! (zlib inflate/deflate around an RC4-style XOR
//! keyed by the 16-byte trailer).

use std::io::{Read, Write};

use crate::flash::tags::define_binary_data_tag::DefineBinaryDataTag;

use super::packer::Packer;
use crate::numconv::{wrap_i32_usize, wrap_usize_i32};

/// MochiCrypt 16-bit packer (Java class).
#[derive(Debug, Clone, Copy, Default)]
pub struct MochiCryptPacker16Bit;

/// Trailer key length (Java `payload.length - 16`).
const KEY_LEN: usize = 16;

/// XOR scramble (Java private `handleXor`,
/// MochiCryptPacker16Bit.java:59-103); symmetric.
#[expect(
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    reason = "int table indices are masked to 0..255; variable names are the local names"
)]
fn handle_xor(payload: &mut [u8]) -> bool {
    if payload.len() < KEY_LEN {
        return false;
    }
    let mut sum_val = [0i32; 256];
    for (outer_idx, slot) in sum_val.iter_mut().enumerate() {
        *slot = wrap_i32_usize(outer_idx);
    }
    let term_count = payload.len() - KEY_LEN;
    let mut inner_idx = 0i32;
    let mut outer_idx = 0usize;
    while outer_idx < 256 {
        inner_idx =
            (inner_idx + sum_val[outer_idx] + i32::from(payload[term_count + (outer_idx & 15)]))
                & 255;
        sum_val.swap(outer_idx, wrap_usize_i32(inner_idx));
        outer_idx += 1;
    }
    let mut term_count = payload.len() - KEY_LEN;
    if term_count > 0x2_0000 {
        term_count = 0x2_0000;
    }
    let (mut outer_idx, mut inner_idx) = (0i32, 0i32);
    let mut third_idx = 0usize;
    while third_idx < term_count {
        outer_idx = (outer_idx + 1) & 255;
        let u_input = sum_val[wrap_usize_i32(outer_idx)];
        inner_idx = (inner_idx + u_input) & 255;
        let v_input = sum_val[wrap_usize_i32(inner_idx)];
        payload[third_idx] ^= sum_val[wrap_usize_i32((u_input + v_input) & 255)] as u8;
        third_idx += 1;
    }
    true
}

impl Packer for MochiCryptPacker16Bit {
    fn suitable_for_binary_data(&self, _data_tag: &DefineBinaryDataTag) -> Option<bool> {
        None
    }

    fn suitable_for_data(&self, _data: &[u8]) -> Option<bool> {
        None
    }

    fn decrypt(&self, data: &[u8], _key: Option<&str>) -> Option<Vec<u8>> {
        let mut payload = data.to_vec();
        if !handle_xor(&mut payload) {
            return None;
        }
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&payload[..])
            .read_to_end(&mut out)
            .ok()?;
        Some(out)
    }

    fn encrypt(&self, data: &[u8], _key: Option<&str>) -> Option<Vec<u8>> {
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(data).ok()?;
        let mut payload = encoder.finish().ok()?;
        if !handle_xor(&mut payload) {
            return None;
        }
        Some(payload)
    }

    fn name(&self) -> &'static str {
        "MochiCrypt 16bit"
    }

    fn identifier(&self) -> &'static str {
        "mochicrypt16"
    }

    fn uses_key(&self) -> bool {
        false
    }
}

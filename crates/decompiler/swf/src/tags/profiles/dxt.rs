// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (subset) of `net.npe.dds.DDSReader` DXT1/DXT5 block
//! decoding (`ddsreader/.../DDSReader.java:206-330,470-527,557-558`),
//! ARGB output order only (the order `BioshockImage.getImage`
//! requests). The DDS container parser and other pixel
//! formats of `DDSReader` are not ported — only the two
//! block decoders the profile tag calls.

use crate::numconv::{wrap_usize_i32, wrap_usize_u32};

/// 5-bit expansion table (Java `BIT5`, `DDSReader.java:557`).
const BIT5: [u32; 32] = [
    0, 8, 16, 25, 33, 41, 49, 58, 66, 74, 82, 90, 99, 107, 115, 123, 132, 140, 148, 156, 165, 173,
    181, 189, 197, 206, 214, 222, 230, 239, 247, 255,
];

/// 6-bit expansion table (Java `BIT6`, `DDSReader.java:558`).
const BIT6: [u32; 64] = [
    0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40, 45, 49, 53, 57, 61, 65, 69, 73, 77, 81, 85, 89, 93,
    97, 101, 105, 109, 113, 117, 121, 125, 130, 134, 138, 142, 146, 150, 154, 158, 162, 166, 170,
    174, 178, 182, 186, 190, 194, 198, 202, 206, 210, 215, 219, 223, 227, 231, 235, 239, 243, 247,
    251, 255,
];

fn u16le(data: &[u8], at: usize) -> u32 {
    u32::from(data[at]) | (u32::from(data[at + 1]) << 8)
}

// Java getDXTColor1 (DDSReader.java:496-501), ARGB order.
fn color1(gamma: u32, alpha: u32) -> u32 {
    let radius_val = BIT5[wrap_usize_u32((gamma & 0xFC00) >> 11)];
    let gain = BIT6[wrap_usize_u32((gamma & 0x07E0) >> 5)];
    let beta = BIT5[wrap_usize_u32(gamma & 0x001F)];
    (alpha << 24) | (radius_val << 16) | (gain << 8) | beta
}

// Java getDXTColor2_1 (DDSReader.java:480-486): 2*c0/3 + c1/3.
fn interp_color_two_to_one(c0: u32, c1: u32, alpha: u32) -> u32 {
    let radius_val = (2 * BIT5[wrap_usize_u32((c0 & 0xFC00) >> 11)]
        + BIT5[wrap_usize_u32((c1 & 0xFC00) >> 11)])
        / 3;
    let gain = (2 * BIT6[wrap_usize_u32((c0 & 0x07E0) >> 5)]
        + BIT6[wrap_usize_u32((c1 & 0x07E0) >> 5)])
        / 3;
    let beta = (2 * BIT5[wrap_usize_u32(c0 & 0x001F)] + BIT5[wrap_usize_u32(c1 & 0x001F)]) / 3;
    (alpha << 24) | (radius_val << 16) | (gain << 8) | beta
}

// Java getDXTColor1_1 (DDSReader.java:488-494): (c0+c1)/2.
fn interp_color_equal(c0: u32, c1: u32, alpha: u32) -> u32 {
    let radius_val = u32::midpoint(
        BIT5[wrap_usize_u32((c0 & 0xFC00) >> 11)],
        BIT5[wrap_usize_u32((c1 & 0xFC00) >> 11)],
    );
    let gain = u32::midpoint(
        BIT6[wrap_usize_u32((c0 & 0x07E0) >> 5)],
        BIT6[wrap_usize_u32((c1 & 0x07E0) >> 5)],
    );
    let beta = u32::midpoint(
        BIT5[wrap_usize_u32(c0 & 0x001F)],
        BIT5[wrap_usize_u32(c1 & 0x001F)],
    );
    (alpha << 24) | (radius_val << 16) | (gain << 8) | beta
}

// Java getDXTColor (DDSReader.java:470-478).
fn dxt_color(c0: u32, c1: u32, alpha: u32, time_param: u32) -> u32 {
    match time_param {
        0 => color1(c0, alpha),
        1 => color1(c1, alpha),
        2 => {
            if c0 > c1 {
                interp_color_two_to_one(c0, c1, alpha)
            } else {
                interp_color_equal(c0, c1, alpha)
            }
        }
        _ => {
            if c0 > c1 {
                interp_color_two_to_one(c1, c0, alpha)
            } else {
                0
            }
        }
    }
}

// Java getDXT5Alpha (DDSReader.java:503-527).
fn dxt5_alpha(a0: u32, a1: u32, time_param: u32) -> u32 {
    if a0 > a1 {
        match time_param {
            0 => a0,
            1 => a1,
            2 => (6 * a0 + a1) / 7,
            3 => (5 * a0 + 2 * a1) / 7,
            4 => (4 * a0 + 3 * a1) / 7,
            5 => (3 * a0 + 4 * a1) / 7,
            6 => (2 * a0 + 5 * a1) / 7,
            _ => (a0 + 6 * a1) / 7,
        }
    } else {
        match time_param {
            0 => a0,
            1 => a1,
            2 => (4 * a0 + a1) / 5,
            3 => (3 * a0 + 2 * a1) / 5,
            4 => (2 * a0 + 3 * a1) / 5,
            5 => (a0 + 4 * a1) / 5,
            6 => 0,
            _ => 255,
        }
    }
}

/// Decode DXT1 blocks to ARGB pixels (Java
/// `DDSReader.decodeDXT1`, lines 206-232). Returns `None`
/// when the buffer is too short (Java would throw).
#[must_use]
pub fn decode_dxt1(width: i32, height: i32, data: &[u8]) -> Option<Vec<u32>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let (weight_val, height) = (wrap_usize_i32(width), wrap_usize_i32(height));
    let mut pixels = vec![0u32; weight_val * height];
    let mut index = 0usize;
    let blocks_w = weight_val.div_ceil(4);
    let blocks_h = height.div_ceil(4);
    for outer_idx in 0..blocks_h {
        for inner_idx in 0..blocks_w {
            if index + 8 > data.len() {
                return None;
            }
            let c0 = u16le(data, index);
            let c1 = u16le(data, index + 2);
            index += 4;
            for third_idx in 0..4 {
                if 4 * outer_idx + third_idx >= height {
                    break;
                }
                if index >= data.len() {
                    return None;
                }
                let byte = data[index];
                index += 1;
                let ts = [
                    u32::from(byte & 0x03),
                    u32::from((byte & 0x0C) >> 2),
                    u32::from((byte & 0x30) >> 4),
                    u32::from((byte & 0xC0) >> 6),
                ];
                for (time_param, px) in ts.iter().enumerate() {
                    let horizontal_pos = 4 * inner_idx + time_param;
                    if horizontal_pos >= weight_val {
                        continue;
                    }
                    pixels[weight_val * (4 * outer_idx + third_idx) + horizontal_pos] =
                        dxt_color(c0, c1, 0xFF, *px);
                }
            }
        }
    }
    Some(pixels)
}

/// Decode DXT5 blocks to ARGB pixels (Java
/// `DDSReader.decodeDXT5`, lines 285-330).
#[must_use]
pub fn decode_dxt5(width: i32, height: i32, data: &[u8]) -> Option<Vec<u32>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let (weight_val, height) = (wrap_usize_i32(width), wrap_usize_i32(height));
    let mut pixels = vec![0u32; weight_val * height];
    let mut index = 0usize;
    let blocks_w = weight_val.div_ceil(4);
    let blocks_h = height.div_ceil(4);
    for outer_idx in 0..blocks_h {
        for inner_idx in 0..blocks_w {
            if index + 16 > data.len() {
                return None;
            }
            let a0 = u32::from(data[index]);
            let a1 = u32::from(data[index + 1]);
            let b0 = u32::from(data[index + 2])
                | (u32::from(data[index + 3]) << 8)
                | (u32::from(data[index + 4]) << 16);
            let b1 = u32::from(data[index + 5])
                | (u32::from(data[index + 6]) << 8)
                | (u32::from(data[index + 7]) << 16);
            let mut alpha_table = [0u32; 16];
            for term_count in 0..8 {
                alpha_table[term_count] = (b0 >> (3 * term_count)) & 0x07;
                alpha_table[term_count + 8] = (b1 >> (3 * term_count)) & 0x07;
            }
            index += 8;
            let c0 = u16le(data, index);
            let c1 = u16le(data, index + 2);
            index += 4;
            for third_idx in 0..4 {
                if 4 * outer_idx + third_idx >= height {
                    break;
                }
                if index >= data.len() {
                    return None;
                }
                let byte = data[index];
                index += 1;
                let ts = [
                    u32::from(byte & 0x03),
                    u32::from((byte & 0x0C) >> 2),
                    u32::from((byte & 0x30) >> 4),
                    u32::from((byte & 0xC0) >> 6),
                ];
                for (time_param, px) in ts.iter().enumerate() {
                    let horizontal_pos = 4 * inner_idx + time_param;
                    if horizontal_pos >= weight_val {
                        continue;
                    }
                    let alpha = dxt5_alpha(a0, a1, alpha_table[4 * third_idx + time_param]);
                    pixels[weight_val * (4 * outer_idx + third_idx) + horizontal_pos] =
                        dxt_color(c0, c1, alpha, *px);
                }
            }
        }
    }
    Some(pixels)
}

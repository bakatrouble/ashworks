// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (subset) of `net.npe.dds.DDSReader` DXT1/DXT5 block
//! decoding (`ddsreader/.../DDSReader.java:206-330,470-527,557-558`),
//! ARGB output order only (the order `BioshockImage.getImage`
//! requests). The DDS container parser and other pixel
//! formats of `DDSReader` are not ported — only the two
//! block decoders the profile tag calls.

#![allow(
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    reason = "DDSReader port keeps Java variable names (c0/c1/a/t) and u32 mask indexing"
)]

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
fn color1(c: u32, a: u32) -> u32 {
    let r = BIT5[((c & 0xFC00) >> 11) as usize];
    let g = BIT6[((c & 0x07E0) >> 5) as usize];
    let b = BIT5[(c & 0x001F) as usize];
    (a << 24) | (r << 16) | (g << 8) | b
}

// Java getDXTColor2_1 (DDSReader.java:480-486): 2*c0/3 + c1/3.
fn color2_1(c0: u32, c1: u32, a: u32) -> u32 {
    let r = (2 * BIT5[((c0 & 0xFC00) >> 11) as usize] + BIT5[((c1 & 0xFC00) >> 11) as usize]) / 3;
    let g = (2 * BIT6[((c0 & 0x07E0) >> 5) as usize] + BIT6[((c1 & 0x07E0) >> 5) as usize]) / 3;
    let b = (2 * BIT5[(c0 & 0x001F) as usize] + BIT5[(c1 & 0x001F) as usize]) / 3;
    (a << 24) | (r << 16) | (g << 8) | b
}

// Java getDXTColor1_1 (DDSReader.java:488-494): (c0+c1)/2.
fn color1_1(c0: u32, c1: u32, a: u32) -> u32 {
    let r = u32::midpoint(
        BIT5[((c0 & 0xFC00) >> 11) as usize],
        BIT5[((c1 & 0xFC00) >> 11) as usize],
    );
    let g = u32::midpoint(
        BIT6[((c0 & 0x07E0) >> 5) as usize],
        BIT6[((c1 & 0x07E0) >> 5) as usize],
    );
    let b = u32::midpoint(BIT5[(c0 & 0x001F) as usize], BIT5[(c1 & 0x001F) as usize]);
    (a << 24) | (r << 16) | (g << 8) | b
}

// Java getDXTColor (DDSReader.java:470-478).
fn dxt_color(c0: u32, c1: u32, a: u32, t: u32) -> u32 {
    match t {
        0 => color1(c0, a),
        1 => color1(c1, a),
        2 => {
            if c0 > c1 {
                color2_1(c0, c1, a)
            } else {
                color1_1(c0, c1, a)
            }
        }
        _ => {
            if c0 > c1 {
                color2_1(c1, c0, a)
            } else {
                0
            }
        }
    }
}

// Java getDXT5Alpha (DDSReader.java:503-527).
fn dxt5_alpha(a0: u32, a1: u32, t: u32) -> u32 {
    if a0 > a1 {
        match t {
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
        match t {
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
    let (w, h) = (width as usize, height as usize);
    let mut pixels = vec![0u32; w * h];
    let mut index = 0usize;
    let blocks_w = w.div_ceil(4);
    let blocks_h = h.div_ceil(4);
    for i in 0..blocks_h {
        for j in 0..blocks_w {
            if index + 8 > data.len() {
                return None;
            }
            let c0 = u16le(data, index);
            let c1 = u16le(data, index + 2);
            index += 4;
            for k in 0..4 {
                if 4 * i + k >= h {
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
                for (t, px) in ts.iter().enumerate() {
                    let x = 4 * j + t;
                    if x >= w {
                        continue;
                    }
                    pixels[w * (4 * i + k) + x] = dxt_color(c0, c1, 0xFF, *px);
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
    let (w, h) = (width as usize, height as usize);
    let mut pixels = vec![0u32; w * h];
    let mut index = 0usize;
    let blocks_w = w.div_ceil(4);
    let blocks_h = h.div_ceil(4);
    for i in 0..blocks_h {
        for j in 0..blocks_w {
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
            for n in 0..8 {
                alpha_table[n] = (b0 >> (3 * n)) & 0x07;
                alpha_table[n + 8] = (b1 >> (3 * n)) & 0x07;
            }
            index += 8;
            let c0 = u16le(data, index);
            let c1 = u16le(data, index + 2);
            index += 4;
            for k in 0..4 {
                if 4 * i + k >= h {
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
                for (t, px) in ts.iter().enumerate() {
                    let x = 4 * j + t;
                    if x >= w {
                        continue;
                    }
                    let a = dxt5_alpha(a0, a1, alpha_table[4 * k + t]);
                    pixels[w * (4 * i + k) + x] = dxt_color(c0, c1, a, *px);
                }
            }
        }
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::{decode_dxt1, decode_dxt5};

    #[test]
    fn dxt1_solid_block() {
        // c0 = 0xFFFF (white), c1 = 0; all indices 0 -> white.
        let data: Vec<u8> = vec![0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let px = decode_dxt1(4, 4, &data).expect("decode");
        assert!(px.iter().all(|&p| p == 0xFFFF_FFFF));
    }

    #[test]
    fn dxt1_interpolated_when_c0_gt_c1() {
        // c0 red 0xF800, c1 blue 0x001F; index 2 bytes: 0b10_10_10_10 = 0xAA.
        let data: Vec<u8> = vec![0x00, 0xF8, 0x1F, 0x00, 0xAA, 0xAA, 0xAA, 0xAA];
        let px = decode_dxt1(4, 4, &data).expect("decode");
        // (2*red + blue)/3: r = 2*255/3 = 170, b = 255/3 = 85.
        assert_eq!(px[0], 0xFFAA_0055);
    }

    #[test]
    fn dxt5_alpha_endpoints() {
        // a0=255, a1=0, indices all 0 -> alpha 255; color white.
        let mut data: Vec<u8> = vec![255, 0];
        data.extend_from_slice(&[0u8; 6]);
        data.extend_from_slice(&[0xFF, 0xFF, 0x00, 0x00]);
        data.extend_from_slice(&[0u8; 4]);
        let px = decode_dxt5(4, 4, &data).expect("decode");
        assert!(px.iter().all(|&p| p == 0xFFFF_FFFF));
    }

    #[test]
    fn truncated_block_returns_none() {
        assert!(decode_dxt1(4, 4, &[0xFF]).is_none());
        assert!(decode_dxt5(4, 4, &[0xFF]).is_none());
    }
}

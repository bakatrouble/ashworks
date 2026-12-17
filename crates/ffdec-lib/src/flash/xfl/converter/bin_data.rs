// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bin-data generators (Java
//! `ImageBinDataGenerator.java:37-121` and
//! `MovieBinDataGenerator.java:35-217`).
//!
//! Deviation: FLV audio decode in the movie
//! generator passes PCM audio through and
//! yields empty decoded audio for compressed
//! codecs (Java uses the full `SoundFormat`
//! decoders, unported — see port map).

use std::io::Write as _;

use crate::flash::xfl::bin_data_output_stream::BinDataOutputStream;

/// Image bin data (Java
/// `ImageBinDataGenerator.generateBinData`):
/// JPEG passes through with a bounds trailer;
/// other formats become the chunked deflated
/// premultiplied-ARGB payload.
#[must_use]
pub fn generate_image_bin_data(
    input: &[u8],
    is_jpeg: bool,
    width: u32,
    height: u32,
    rgba: Option<&[u8]>,
) -> Vec<u8> {
    let mut out = BinDataOutputStream::new();
    if is_jpeg {
        out.write_slice(input);
        out.write_ui32(0);
        out.write_ui32(i64::from(width * 20));
        out.write_ui32(0);
        out.write_ui32(i64::from(height * 20));
        return out.into_bytes();
    }
    let Some(rgba) = rgba else {
        return out.into_bytes();
    };
    out.write_byte(0x03);
    out.write_byte(0x05);
    out.write_ui16(i32::try_from(width * 4).unwrap_or(0));
    out.write_ui16(width.cast_signed());
    out.write_ui16(height.cast_signed());
    out.write_ui32(0);
    out.write_ui32(i64::from(width * 20));
    out.write_ui32(0);
    out.write_ui32(i64::from(height * 20));
    out.write_byte(0x01);
    out.write_byte(0x01);
    let mut raw = Vec::with_capacity(rgba.len());
    for pixel in rgba.as_chunks::<4>().0 {
        let (r, g, b, a) = (pixel[0], pixel[1], pixel[2], pixel[3]);
        let premul = |c: u8| -> u8 {
            if a == 255 {
                c
            } else {
                u8::try_from((u16::from(c) * u16::from(a)) / 256).unwrap_or(0)
            }
        };
        let alpha = if a != 0 && a != 255 { a + 1 } else { a };
        raw.extend_from_slice(&[alpha, premul(r), premul(g), premul(b)]);
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(1));
    let _ = encoder.write_all(&raw);
    let compressed = encoder.finish().unwrap_or_default();
    let mut pos = 0;
    while pos < compressed.len() {
        let cnt = (compressed.len() - pos).min(2048);
        out.write_ui16(i32::try_from(cnt).unwrap_or(0));
        out.write_slice(&compressed[pos..pos + cnt]);
        pos += cnt;
    }
    out.write_ui16(0);
    out.into_bytes()
}

/// Empty movie bin data (Java
/// `MovieBinDataGenerator.generateEmptyBinData`
/// literal).
#[must_use]
pub fn generate_empty_movie_bin_data() -> Vec<u8> {
    vec![
        0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xA0, 0x00, 0x00, 0x00, 0x78,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x59, 0x40, 0x18,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFE, 0xFF, 0x00, 0x00, 0x00, 0x00,
    ]
}

pub use super::bin_data_movie::generate_movie_bin_data;

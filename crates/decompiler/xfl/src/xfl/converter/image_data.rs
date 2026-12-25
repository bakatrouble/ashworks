// SPDX-License-Identifier: LGPL-3.0-or-later
//! Image tag -> export bytes (Java
//! `ImageTag.getConvertedImageData()` /
//! `getImageFormat()` in `convertMedia`,
//! `XFLConverter.java:2512-2620`): JPEG tags
//! pass through, lossless tags decode to PNG,
//! JPEG3/4 alpha merges to PNG.

use std::io::Read as _;

use flate2::read::ZlibDecoder;

use ffdec_swf::helpers::jpeg_fixer::fix_jpeg;
use ffdec_swf::numconv::{wrap_u8_u16, wrap_usize_u32};
use ffdec_swf::tags::resolved_tag::ResolvedTag;

/// Converted image payload.
#[derive(Debug, Clone)]
pub struct ConvertedImage {
    /// File bytes.
    pub bytes: Vec<u8>,
    /// Converted format extension (Java
    /// `ImageFormat.getExtension()`).
    pub extension: &'static str,
    /// Pixel width (Java `image.getWidth()`).
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Original format was JPEG (Java
    /// `isJPEG` attr source).
    pub original_jpeg: bool,
}

/// Signature format detection (Java
/// `ImageTag.getImageFormat(byte[])`).
#[must_use]
pub fn signature_extension(data: &[u8]) -> &'static str {
    if data.len() >= 2 && data[0] == 0xFF && data[1] == 0xD8 {
        ".jpg"
    } else if data.len() >= 6 && (&data[..6] == b"GIF87a" || &data[..6] == b"GIF89a") {
        ".gif"
    } else if data.len() >= 8 && &data[..8] == b"\x89PNG\r\n\x1a\n" {
        ".png"
    } else {
        ".jpg"
    }
}

fn jpeg_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    // Minimal SOF marker scan (Java AWT
    // ImageIO read dimensions).
    let mut i = 2usize;
    while i + 9 < data.len() {
        if data[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = data[i + 1];
        if (0xC0..=0xCF).contains(&marker) && marker != 0xC4 && marker != 0xC8 && marker != 0xCC {
            let height = u16::from_be_bytes([data[i + 5], data[i + 6]]);
            let width = u16::from_be_bytes([data[i + 7], data[i + 8]]);
            return Some((u32::from(width), u32::from(height)));
        }
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if i + 3 >= data.len() {
            break;
        }
        let len = usize::from(u16::from_be_bytes([data[i + 2], data[i + 3]]));
        if len < 2 {
            break;
        }
        i += 2 + len;
    }
    None
}

fn zlib_decompress(data: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(data);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).ok()?;
    Some(out)
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, entry) in table.iter_mut().enumerate() {
        let mut c = u32::try_from(n).unwrap_or(0);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *entry = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc = table[usize::try_from((crc ^ u32::from(*byte)) & 0xFF).unwrap_or(0)] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn png_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let mut crc_data = Vec::with_capacity(4 + data.len());
    crc_data.extend_from_slice(&kind);
    crc_data.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
}

/// Encode RGBA rows as PNG (filter-none).
#[must_use]
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let mut raw = Vec::with_capacity((rgba.len()) + wrap_usize_u32(height));
    let row_len = wrap_usize_u32(width) * 4;
    for row in rgba.chunks(row_len) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = encoder.write_all(&raw);
    let compressed = encoder.finish().unwrap_or_default();
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    png_chunk(&mut out, *b"IHDR", &ihdr);
    png_chunk(&mut out, *b"IDAT", &compressed);
    png_chunk(&mut out, *b"IEND", &[]);
    out
}

fn lossless_to_rgba(
    format: i32,
    width: i32,
    height: i32,
    color_table_size: i32,
    zlib_data: &[u8],
    palette_entry_len: usize,
) -> Option<(u32, u32, Vec<u8>)> {
    let data = zlib_decompress(zlib_data)?;
    let pixel_width = usize::try_from(width).ok()?;
    let pixel_height = usize::try_from(height).ok()?;
    let pixel_count = pixel_width.checked_mul(pixel_height)?;
    let pixel_bytes = pixel_count.checked_mul(4)?;
    if pixel_count == 0 {
        return None;
    }
    let mut rgba = Vec::with_capacity(pixel_bytes.min(data.len().saturating_mul(4)));
    match format {
        3 => {
            // 8-bit colormapped (Lossless2: ARGB
            // palette, Lossless: RGB palette).
            let entries = usize::try_from(color_table_size).ok()? + 1;
            let entry_len = palette_entry_len;
            let palette = &data.get(..entries * entry_len)?;
            let indices = &data[entries * entry_len..];
            for index in indices.iter().take(pixel_count) {
                let base = usize::from(*index) * entry_len;
                let entry = palette.get(base..base + entry_len)?;
                if entry_len == 4 {
                    rgba.extend_from_slice(&[entry[1], entry[2], entry[3], entry[0]]);
                } else {
                    rgba.extend_from_slice(&[entry[0], entry[1], entry[2], 255]);
                }
            }
        }
        4 => {
            for chunk in data.as_chunks::<2>().0.iter().take(pixel_count) {
                let value = u16::from_be_bytes([chunk[0], chunk[1]]);
                let r = wrap_u8_u16((value >> 10) & 0x1F);
                let g = wrap_u8_u16((value >> 5) & 0x1F);
                let b = wrap_u8_u16(value & 0x1F);
                rgba.extend_from_slice(&[
                    (r << 3) | (r >> 2),
                    (g << 3) | (g >> 2),
                    (b << 3) | (b >> 2),
                    255,
                ]);
            }
        }
        5 => {
            for chunk in data.as_chunks::<4>().0.iter().take(pixel_count) {
                rgba.extend_from_slice(&[chunk[1], chunk[2], chunk[3], chunk[0]]);
            }
        }
        _ => return None,
    }
    if rgba.len() != pixel_bytes {
        return None;
    }
    Some((width.cast_unsigned(), height.cast_unsigned(), rgba))
}

/// Convert an image tag to export bytes
/// (Java `getConvertedImageData`).
#[must_use]
pub fn convert_image(tag: &ResolvedTag, jpeg_tables: &[u8]) -> Option<ConvertedImage> {
    match tag {
        ResolvedTag::DefineBits(t) => {
            let mut bytes = t.jpeg_data.get_range_data();
            if bytes.len() < 2 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
                let mut joined = jpeg_tables.to_vec();
                joined.extend_from_slice(&bytes);
                bytes = joined;
            }
            let (width, height) = jpeg_dimensions(&bytes).unwrap_or((0, 0));
            Some(ConvertedImage {
                bytes,
                extension: ".jpg",
                width,
                height,
                original_jpeg: true,
            })
        }
        ResolvedTag::DefineBitsJpeg2(t) => {
            let bytes = t.image_data.get_range_data();
            let extension = signature_extension(&bytes);
            let (width, height) = if extension == ".jpg" {
                jpeg_dimensions(&bytes).unwrap_or((0, 0))
            } else {
                png_dimensions(&bytes).unwrap_or((0, 0))
            };
            Some(ConvertedImage {
                bytes,
                extension,
                width,
                height,
                original_jpeg: extension == ".jpg",
            })
        }
        ResolvedTag::DefineBitsJpeg3(t) => convert_jpeg3(
            &t.image_data.get_range_data(),
            &t.bitmap_alpha_data.get_range_data(),
        ),
        ResolvedTag::DefineBitsJpeg4(t) => convert_jpeg3(
            &t.image_data.get_range_data(),
            &t.bitmap_alpha_data.get_range_data(),
        ),
        ResolvedTag::DefineBitsLossless(t) => {
            let (w, h, rgba) = lossless_to_rgba(
                t.bitmap_format,
                t.bitmap_width,
                t.bitmap_height,
                t.bitmap_color_table_size,
                &t.zlib_bitmap_data.get_range_data(),
                3,
            )?;
            Some(ConvertedImage {
                bytes: encode_png_rgba(w, h, &rgba),
                extension: ".png",
                width: w,
                height: h,
                original_jpeg: false,
            })
        }
        ResolvedTag::DefineBitsLossless2(t) => {
            let (w, h, rgba) = lossless_to_rgba(
                t.bitmap_format,
                t.bitmap_width,
                t.bitmap_height,
                t.bitmap_color_table_size,
                &t.zlib_bitmap_data.get_range_data(),
                4,
            )?;
            Some(ConvertedImage {
                bytes: encode_png_rgba(w, h, &rgba),
                extension: ".png",
                width: w,
                height: h,
                original_jpeg: false,
            })
        }
        _ => None,
    }
}

fn png_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() < 24 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
    let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
    Some((width, height))
}

fn convert_jpeg3(image_data: &[u8], alpha_data: &[u8]) -> Option<ConvertedImage> {
    // Java `DefineBitsJPEG3Tag.getImage()` / `getOriginalImageData()`
    // repair concatenated JPEG streams through JpegFixer before
    // decoding or passing the bytes through
    // (`DefineBitsJPEG3Tag.java:188-216`).
    let fixed = fix_jpeg(image_data);
    let extension = signature_extension(image_data);
    if alpha_data.is_empty() {
        let (width, height) = if extension == ".jpg" {
            jpeg_dimensions(&fixed).unwrap_or((0, 0))
        } else {
            png_dimensions(&fixed).unwrap_or((0, 0))
        };
        return Some(ConvertedImage {
            bytes: fixed,
            extension,
            width,
            height,
            original_jpeg: extension == ".jpg",
        });
    }
    // Merge alpha plane into RGBA and PNG-encode
    // (Java ImageTag converted data for
    // HasSeparateAlphaChannel).
    let img = image::load_from_memory(&fixed).ok()?;
    let mut rgba = img.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    let alpha = zlib_decompress(alpha_data)?;
    if alpha.len() == wrap_usize_u32(width * height) {
        for (pixel, a) in rgba.pixels_mut().zip(alpha.iter()) {
            pixel[3] = *a;
        }
    }
    Some(ConvertedImage {
        bytes: encode_png_rgba(width, height, rgba.as_raw()),
        extension: ".png",
        width,
        height,
        original_jpeg: extension == ".jpg",
    })
}

/// Extension for bitmap fill/instance paths
/// (Java `getImageFormat().getExtension()` on
/// the converted image).
#[must_use]
pub fn image_extension(tag: &ResolvedTag) -> &'static str {
    match tag {
        ResolvedTag::DefineBitsJpeg3(t) => {
            if t.bitmap_alpha_data.get_range_data().is_empty() {
                signature_extension(&t.image_data.get_range_data())
            } else {
                ".png"
            }
        }
        ResolvedTag::DefineBitsJpeg4(t) => {
            if t.bitmap_alpha_data.get_range_data().is_empty() {
                signature_extension(&t.image_data.get_range_data())
            } else {
                ".png"
            }
        }
        ResolvedTag::DefineBitsLossless(_) | ResolvedTag::DefineBitsLossless2(_) => ".png",
        ResolvedTag::DefineBitsJpeg2(t) => signature_extension(&t.image_data.get_range_data()),
        _ => ".jpg",
    }
}

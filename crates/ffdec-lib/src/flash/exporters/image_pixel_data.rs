// SPDX-License-Identifier: LGPL-3.0-or-later
//! Pixel extraction for image tags: the Rust-side equivalent
//! of the Java `ImageTag.getImage()`/`SerializableImage`
//! surface (`flash/tags/base/ImageTag.java`,
//! `DefineBitsLosslessTag.java:239-281`,
//! `DefineBitsLossless2Tag.java:244-281`,
//! `SWFInputStream.java:3709-3831` PIX15/PIX24/COLORMAPDATA
//! readers) plus `ImageTagBufferedImage.java` consumers.
//!
//! Format-surface parity vs Java AWT/ImageIO: JPEG decoding
//! uses the `image` crate's JPEG decoder (Java: ImageIO);
//! lossless SWF bitmaps are inflated with `flate2` (Java:
//! `Inflater`) and unpacked per the SWF spec layouts the Java
//! readers implement. Lossless2 (premultiplied ARGB in file)
//! bytes are emitted as straight RGBA — Java's
//! `TYPE_INT_ARGB_PRE` round-trips through AWT un-premultiply
//! on PNG write; the difference only shows on
//! semi-transparent pixels and is documented here.

use std::io::Read;

use crate::flash::helpers::jpeg_fixer::fix_jpeg;
use image::{DynamicImage, GenericImageView, RgbaImage};

/// Failure modes of pixel extraction.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImagePixelError {
    /// zlib payload did not inflate.
    #[error("zlib inflate failed: {0}")]
    Inflate(String),
    /// Inflated payload shorter than the format requires.
    #[error("bitmap data too short: need {need} bytes at {at}, have {have}")]
    Truncated {
        /// Byte offset of the short read.
        at: usize,
        /// Bytes required.
        need: usize,
        /// Bytes available.
        have: usize,
    },
    /// Unknown lossless bitmap format.
    #[error("unknown lossless bitmap format {0}")]
    UnknownFormat(i32),
    /// JPEG decode failed.
    #[error("jpeg decode failed: {0}")]
    Jpeg(String),
    /// Zero/negative dimensions from the tag.
    #[error("invalid dimensions {0}x{1}")]
    BadDimensions(i32, i32),
}

fn inflate(data: &[u8]) -> Result<Vec<u8>, ImagePixelError> {
    let mut decoder = flate2::read::ZlibDecoder::new(data);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| ImagePixelError::Inflate(e.to_string()))?;
    Ok(out)
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ImagePixelError> {
        let end = self.pos + n;
        if end > self.data.len() {
            return Err(ImagePixelError::Truncated {
                at: self.pos,
                need: n,
                have: self.data.len() - self.pos.min(self.data.len()),
            });
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn align4(&mut self) {
        while !self.pos.is_multiple_of(4) {
            self.pos += 1;
        }
    }
}

/// Decode a JPEG byte stream (with optional `JPEGTables`
/// prefix reconstruction) to RGBA (Java `getImage` via
/// ImageIO; `DefineBitsTag.getOriginalImageData` tables join).
pub fn decode_jpeg(jpeg: &[u8], jpeg_tables: Option<&[u8]>) -> Result<RgbaImage, ImagePixelError> {
    let mut owned: Vec<u8>;
    let bytes: &[u8] = match jpeg_tables {
        Some(tables) if !jpeg.starts_with(&[0xFF, 0xD8]) => {
            owned = Vec::with_capacity(tables.len() + jpeg.len());
            owned.extend_from_slice(tables);
            owned.extend_from_slice(jpeg);
            &owned
        }
        _ => jpeg,
    };
    // Java decodes via getOriginalImageData()
    // (DefineBitsJPEG*Tag), which runs JpegFixer
    // over the stream first.
    let fixed = fix_jpeg(bytes);
    let img = image::load_from_memory_with_format(&fixed, image::ImageFormat::Jpeg)
        .map_err(|e| ImagePixelError::Jpeg(e.to_string()))?;
    Ok(img.to_rgba8())
}

/// Inflate a separate alpha channel to raw bytes (Java
/// `HasSeparateAlphaChannel.getImageAlpha`).
pub fn apply_alpha_bytes(alpha_data: &[u8]) -> Result<Vec<u8>, ImagePixelError> {
    inflate(alpha_data)
}

/// Apply a zlib-inflated per-pixel alpha channel (Java
/// `DefineBitsJPEG3Tag`/`JPEG4Tag.getImage` alpha compositing).
pub fn apply_alpha(mut img: RgbaImage, alpha_data: &[u8]) -> Result<RgbaImage, ImagePixelError> {
    let alpha = inflate(alpha_data)?;
    for (pixel, a) in img.pixels_mut().zip(alpha.iter()) {
        pixel[3] = *a;
    }
    Ok(img)
}

/// Unpack a lossless bitmap (Java `getImage` of
/// `DefineBitsLosslessTag`/`DefineBitsLossless2Tag`).
/// `alpha` selects the v2 layout (RGBA palette, alpha kept);
/// v1 forces opaque alpha and RGB palette entries.
pub fn decode_lossless(
    format: i32,
    width: i32,
    height: i32,
    color_table_size: i32,
    zlib_data: &[u8],
    alpha: bool,
) -> Result<RgbaImage, ImagePixelError> {
    if width <= 0 || height <= 0 {
        return Err(ImagePixelError::BadDimensions(width, height));
    }
    #[expect(clippy::cast_sign_loss, reason = "guarded positive above")]
    let (w, h) = (width as u32, height as u32);
    let raw = inflate(zlib_data)?;
    let mut cur = Cursor { data: &raw, pos: 0 };
    let mut img = RgbaImage::new(w, h);

    // Colormapped palette (Java COLORMAPDATA/ALPHACOLORMAPDATA).
    let palette: Vec<[u8; 4]> = if format == 3 {
        let entries = usize::try_from(color_table_size.max(0)).unwrap_or(0) + 1;
        let bytes: &'_ [u8] = cur.take(entries * if alpha { 4 } else { 3 })?;
        bytes
            .chunks_exact(if alpha { 4 } else { 3 })
            .map(|c| {
                if alpha {
                    [c[0], c[1], c[2], c[3]]
                } else {
                    [c[0], c[1], c[2], 255]
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    for y in 0..h {
        for x in 0..w {
            let px: [u8; 4] = match format {
                3 => {
                    let idx = usize::from(cur.take(1)?[0]);
                    palette.get(idx).copied().unwrap_or([0, 0, 0, 255])
                }
                4 => {
                    // PIX15: UB[1] reserved, UB[5] r/g/b, <<3 expand.
                    let b = cur.take(2)?;
                    let v = (u16::from(b[0]) << 8) | u16::from(b[1]);
                    let red = ((v >> 10) & 0x1F) as u8;
                    let green = ((v >> 5) & 0x1F) as u8;
                    let blue = (v & 0x1F) as u8;
                    [red << 3, green << 3, blue << 3, 255]
                }
                5 => {
                    let b = cur.take(4)?;
                    // PIX24/ARGB32: reserved/alpha, R, G, B.
                    let a = if alpha { b[0] } else { 255 };
                    [b[1], b[2], b[3], a]
                }
                other => return Err(ImagePixelError::UnknownFormat(other)),
            };
            img.put_pixel(x, y, image::Rgba(px));
        }
        if format == 3 || format == 4 {
            cur.align4();
        }
    }
    Ok(img)
}

/// Dimensions of a decoded image (`getImageDimension`).
#[must_use]
pub fn dimensions(img: &DynamicImage) -> (u32, u32) {
    img.dimensions()
}

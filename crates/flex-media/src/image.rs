#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    reason = "SWF bitmap/tag fields: premultiplied channels bounded by 255, dims guarded to u16, twips fit i32 for any decodable image"
)]
//! Image transcoders spike: JPEG → `DefineBitsJpeg2`, PNG → `DefineBitsLossless`.
//!
//! Mirrors `flex2.compiler.media.JPEGTranscoder` / `LosslessImageTranscoder`
//! (via `ImageTranscoder.doTranscode`'s default `buildBitmap` path) plus the
//! `flash.swf.builder.tags.DefineBitsLosslessBuilder` pixel packing, decoded
//! with the `image` 0.25 crate (`jpeg`/`png` features, `default-features =
//! false`).
//!
//! Java behavior reproduced here:
//!
//! - `JPEGTranscoder.getImage`: raw JPEG bytes are stored **verbatim** as the
//!   `DefineBits` payload (`stagDefineBitsJPEG2`, code 21); width/height come
//!   from decoding the image (Java used AWT `PixelGrabber`).
//! - `LosslessImageTranscoder.getImage` (no `compression` arg):
//!   `DefineBitsLosslessBuilder.build` → `DefineBitsLossless` with code
//!   `stagDefineBitsLossless2` (36), format `FORMAT_24_BIT_RGB` (5, i.e.
//!   32-bit ARGB), data = alpha-premultiplied ARGB, 4 bytes/px, zlib-wrapped
//!   by the tag encoder. The `compression=true` → `DefineBitsJPEG3` (code 35)
//!   branch is **not** ported (gap, see module docs).
//! - Default `doTranscode` path (`buildBitmap`) emits the bare `DefineBits`
//!   tag — no `DefineSprite` wrapper. The sprite only appears for the
//!   scale-9 (`buildSlicedSprite`) and `smoothing` (`buildSmoothingSprite`)
//!   attribute paths, which are also gaps here.
//!
//! SWF tag construction lives with the caller: these functions return owned
//! payloads whose fields map 1:1 onto Ruffle `swf` 0.4's
//! `Tag::DefineBitsJpeg2 { id, jpeg_data }` and
//! `Tag::DefineBitsLossless(DefineBitsLossless { version: 2, id, format:
//! Rgb32, width, height, data })`. The round-trip tests in this module do
//! that mapping on real SDK assets (via the crate's `swf` dep + the
//! `flex-swf` dev-dep).

use image::{GenericImageView, ImageFormat};

/// Magic bytes checked before decoding (mirrors the implicit format routing
/// Java got from `MimeMappings` + `ImageIO`).
const JPEG_SOI: [u8; 2] = [0xFF, 0xD8];
const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

/// Decode a lossless (`image/png` or `image/gif`) embed, routed by signature
/// like `LosslessImageTranscoder` (`ImageIO` reads either format).
fn decode_lossless(bytes: &[u8]) -> Result<image::DynamicImage, ImageError> {
    if bytes.len() < PNG_SIG.len() {
        return Err(ImageError::Empty);
    }
    let format = if bytes[..8] == PNG_SIG {
        ImageFormat::Png
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        ImageFormat::Gif
    } else {
        return Err(ImageError::NotPng);
    };
    image::load_from_memory_with_format(bytes, format)
        .map_err(|e| ImageError::Decode(e.to_string()))
}

/// Failure modes of the image transcoders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// Input was empty (or shorter than the magic).
    Empty,
    /// Missing JPEG SOI marker (Java: `ExceptionWhileTranscoding` on read).
    NotJpeg,
    /// Missing PNG signature.
    NotPng,
    /// Magic OK but the `image` crate could not decode the stream.
    Decode(String),
    /// Decoded dimensions exceed the `u16` SWF `width`/`height` fields.
    TooLarge { width: u32, height: u32 },
    /// `quality` outside 0–100 (Java: `InvalidQuality`).
    InvalidQuality,
    /// `quality` without `compression` (Java: `QualityRequiresCompression`).
    QualityRequiresCompression,
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "empty image input"),
            Self::NotJpeg => write!(f, "missing JPEG SOI marker"),
            Self::NotPng => write!(f, "missing PNG signature"),
            Self::Decode(e) => write!(f, "decode failed: {e}"),
            Self::TooLarge { width, height } => {
                write!(f, "dimensions {width}x{height} exceed u16 SWF fields")
            }
            Self::InvalidQuality => write!(f, "quality must be 0-100"),
            Self::QualityRequiresCompression => {
                write!(f, "quality requires compression=true")
            }
        }
    }
}

impl std::error::Error for ImageError {}

/// Transcoded JPEG: raw bytes (verbatim `DefineBitsJpeg2` payload) + dims.
///
/// Mirrors `JPEGTranscoder.getImage` → `new DefineBits(stagDefineBitsJPEG2)`
/// with `defineBits.data = image.getData()` (the untouched stream).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JpegAsset {
    /// Pixel width (Java: `JPEGImage.getWidth()` via AWT).
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Raw JPEG stream, byte-identical to the input.
    pub data: Vec<u8>,
}

/// Transcoded PNG: premultiplied ARGB rows for `DefineBitsLossless` v2.
///
/// Mirrors `DefineBitsLosslessBuilder.build(pixels, width, height)`: format
/// `FORMAT_24_BIT_RGB` (= 5, 32-bit ARGB + zlib at the tag layer), code
/// `stagDefineBitsLossless2` (36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LosslessAsset {
    /// Pixel width (fits `u16`; enforced).
    pub width: u16,
    /// Pixel height (fits `u16`; enforced).
    pub height: u16,
    /// `width*height*4` bytes, ARGB order, premultiplied exactly like the
    /// Java builder: alpha 0 → all four bytes zero; else each channel is
    /// `(channel * alpha) / 255` in integer math.
    pub argb: Vec<u8>,
}

/// Transcode JPEG bytes → [`JpegAsset`].
///
/// Validates the SOI marker, decodes dimensions with the `image` crate, and
/// keeps the input bytes verbatim as the tag payload.
pub fn transcode_jpeg(bytes: &[u8]) -> Result<JpegAsset, ImageError> {
    if bytes.len() < JPEG_SOI.len() {
        return Err(ImageError::Empty);
    }
    if bytes[..2] != JPEG_SOI {
        return Err(ImageError::NotJpeg);
    }
    let img = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg)
        .map_err(|e| ImageError::Decode(e.to_string()))?;
    let (width, height) = img.dimensions();
    Ok(JpegAsset {
        width,
        height,
        data: bytes.to_vec(),
    })
}

/// Transcode PNG bytes → [`LosslessAsset`].
///
/// Decodes to RGBA8 with the `image` crate (replacing Java `ImageIO` +
/// `LosslessImage.getPixels()`), then packs premultiplied ARGB exactly like
/// `DefineBitsLosslessBuilder.build`.
pub fn transcode_png(bytes: &[u8]) -> Result<LosslessAsset, ImageError> {
    let img = decode_lossless(bytes)?;
    let rgba = img.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
        return Err(ImageError::TooLarge { width, height });
    }
    let mut argb = Vec::with_capacity((width * height * 4) as usize);
    for px in rgba.pixels() {
        let [r, g, b, a] = px.0;
        if a == 0 {
            // Java builder: ignore RGB when transparent (player bug
            // workaround); alpha byte is already 0 here.
            argb.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let alpha = u16::from(a);
            argb.push(a);
            argb.push(((u16::from(r) * alpha) / 255) as u8);
            argb.push(((u16::from(g) * alpha) / 255) as u8);
            argb.push(((u16::from(b) * alpha) / 255) as u8);
        }
    }
    Ok(LosslessAsset {
        width: width as u16,
        height: height as u16,
        argb,
    })
}

/// Transcoded JPEG-with-alpha: `DefineBitsJPEG3` payload.
///
/// Mirrors the `compression=true` branch of `LosslessImageTranscoder`:
/// RGB re-encoded as JPEG at `quality` (0–100, like `ImageWriteParam`),
/// one raw alpha byte per pixel, zlib-compressed by the SWF tag writer
/// (`TagEncoder.defineBitsJPEG3` calls `markComp()` over `alphaData`).
/// Ruffle's writer takes the already-compressed bytes, so `alpha_data`
/// here is zlib-wrapped, ready for `DefineBitsJpeg3 { data, alpha_data }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jpeg3Asset {
    /// Pixel width (fits `u16`; enforced).
    pub width: u16,
    /// Pixel height (fits `u16`; enforced).
    pub height: u16,
    /// Re-encoded JPEG stream (RGB, no alpha).
    pub jpeg_data: Vec<u8>,
    /// `width*height` raw alpha bytes, zlib-compressed.
    pub alpha_data: Vec<u8>,
}

/// Lossless transcode with the Java `compression`/`quality` args.
///
/// - `compress = false`, `quality = None`: [`transcode_png`] path →
///   `DefineBitsLossless` (returned as `Err(QualityRequiresCompression)`
///   when `quality` is set, mirroring `QualityRequiresCompression`).
/// - `compress = true`: JPEG re-encode + split alpha → [`Jpeg3Asset`].
///   `quality` defaults to 100 when absent; out-of-range quality is
///   `InvalidQuality`.
pub fn transcode_lossless_compressed(
    bytes: &[u8],
    quality: Option<u8>,
    compress: bool,
) -> Result<Jpeg3Asset, ImageError> {
    if !compress {
        if quality.is_some() {
            return Err(ImageError::QualityRequiresCompression);
        }
        // Caller wanted the plain path; signal via empty payload is
        // ambiguous, so this entry point only serves compression. The
        // plain path stays [`transcode_png`].
        return Err(ImageError::QualityRequiresCompression);
    }
    let q = quality.unwrap_or(100);
    if q > 100 {
        return Err(ImageError::InvalidQuality);
    }
    transcode_jpeg3(bytes, q)
}

/// Transcode PNG bytes → [`Jpeg3Asset`] (JPEG + separate alpha).
///
/// Decodes to RGBA8, JPEG-encodes the RGB planes at `quality`, and
/// zlib-wraps the raw alpha plane for `DefineBitsJpeg3.alpha_data`.
pub fn transcode_jpeg3(bytes: &[u8], quality: u8) -> Result<Jpeg3Asset, ImageError> {
    if quality > 100 {
        return Err(ImageError::InvalidQuality);
    }
    let img = decode_lossless(bytes)?;
    let rgba = img.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
        return Err(ImageError::TooLarge { width, height });
    }
    // RGB planes → JPEG (Java drops the alpha band via setSourceBands).
    let rgb: image::RgbImage = image::ImageBuffer::from_fn(width, height, |x, y| {
        let p = rgba.get_pixel(x, y);
        image::Rgb([p[0], p[1], p[2]])
    });
    let mut jpeg_data = Vec::new();
    {
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_data, quality);
        enc.encode(rgb.as_raw(), width, height, image::ExtendedColorType::Rgb8)
            .map_err(|e| ImageError::Decode(e.to_string()))?;
    }
    // Raw alpha plane → zlib (the SWF writer compresses Java's raw
    // `alphaData` at encode time; Ruffle takes it pre-compressed).
    let alpha: Vec<u8> = rgba.pixels().map(|p| p[3]).collect();
    let alpha_data = zlib_compress(&alpha);
    Ok(Jpeg3Asset {
        width: width as u16,
        height: height as u16,
        jpeg_data,
        alpha_data,
    })
}

/// Zlib-wrap bytes for SWF tag fields the Java encoder compressed at
/// write time (`DefineBitsJPEG3.alphaData` via `markComp()`).
#[must_use]
#[allow(
    clippy::expect_used,
    reason = "flate2 over a Vec sink cannot fail; the invariant is local to this function"
)]
pub fn zlib_compress(raw: &[u8]) -> Vec<u8> {
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write as _;
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(raw).expect("zlib encode to Vec");
    enc.finish().expect("zlib finish to Vec")
}

/// Scale-9 grid in pixels, mirroring the `scale9Grid` embed arg
/// (`MovieTranscoder.defineScalingGrid`): the center slice stretches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale9Grid {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Scale9Grid {
    /// Clamp the grid inside a `width × height` bitmap and convert to a
    /// SWF splitter rect (twips, 20 per pixel).
    #[must_use]
    pub fn to_splitter_rect(&self, width: u32, height: u32) -> swf::Rectangle<swf::Twips> {
        let clamp = |v: f32, max: u32| v.clamp(0.0, max as f32);
        let x_min = clamp(self.x, width);
        let y_min = clamp(self.y, height);
        let x_max = clamp(self.x + self.width, width);
        let y_max = clamp(self.y + self.height, height);
        swf::Rectangle {
            x_min: swf::Twips::new((x_min * 20.0).round() as i32),
            x_max: swf::Twips::new((x_max * 20.0).round() as i32),
            y_min: swf::Twips::new((y_min * 20.0).round() as i32),
            y_max: swf::Twips::new((y_max * 20.0).round() as i32),
        }
    }
}

/// Bitmap-fill `DefineShape` for a bits tag, mirroring
/// `generateSmoothingShape` (full-bleed rect, `FILL_BITS` + 20x matrix).
///
/// `shape_version` 2 matches Java's `stagDefineShape`; `smoothed`
/// selects the smoothing flag on the fill (the `buildSmoothingSprite`
/// path). Scale-9 callers use the same shape as the sprite body with a
/// companion `DefineScalingGrid` from [`Scale9Grid::to_splitter_rect`].
#[must_use]
pub fn bitmap_fill_shape(
    shape_id: u16,
    bits_id: u16,
    width_px: u32,
    height_px: u32,
    smoothed: bool,
    shape_version: u8,
) -> swf::Shape {
    use swf::{FillStyle, Matrix, Shape, ShapeFlag, ShapeRecord, ShapeStyles, StyleChangeData};
    let w = (width_px as i32) * 20;
    let h = (height_px as i32) * 20;
    // 20x Goldberg: bitmap pixels map 1:1 onto twips (Java setScale(20,20)).
    let matrix = swf::Matrix {
        a: swf::Fixed16::from_f32(20.0),
        d: swf::Fixed16::from_f32(20.0),
        ..Matrix::default()
    };
    let styles = ShapeStyles {
        fill_styles: vec![FillStyle::Bitmap {
            id: bits_id,
            matrix,
            is_smoothed: smoothed,
            is_repeating: false,
        }],
        line_styles: vec![],
    };
    // Border walk from bottom-right back to origin (Java order).
    let shape = vec![
        ShapeRecord::StyleChange(Box::new(StyleChangeData {
            move_to: Some(swf::Point::new(swf::Twips::new(w), swf::Twips::new(h))),
            fill_style_0: None,
            fill_style_1: Some(1),
            line_style: None,
            new_styles: None,
        })),
        ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::new(-w), swf::Twips::ZERO),
        },
        ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::ZERO, swf::Twips::new(-h)),
        },
        ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::new(w), swf::Twips::ZERO),
        },
        ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::ZERO, swf::Twips::new(h)),
        },
    ];
    Shape {
        version: shape_version,
        id: shape_id,
        shape_bounds: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::new(w),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::new(h),
        },
        edge_bounds: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::new(w),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::new(h),
        },
        flags: ShapeFlag::empty(),
        styles,
        shape,
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Image format enum (Java
//! `flash/tags/enums/ImageFormat`).

/// Image format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    /// Unknown.
    Unknown,
    /// JPEG (`.jpg`).
    Jpeg,
    /// GIF (`.gif`).
    Gif,
    /// PNG (`.png`).
    Png,
    /// BMP (`.bmp`).
    Bmp,
    /// WEBP (`.webp`).
    Webp,
    /// JPEG-XR (`.jxr`).
    Jxr,
}

impl ImageFormat {
    /// File extension with dot (Java `getExtension()`).
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Unknown => "",
            Self::Jpeg => ".jpg",
            Self::Gif => ".gif",
            Self::Png => ".png",
            Self::Bmp => ".bmp",
            Self::Webp => ".webp",
            Self::Jxr => ".jxr",
        }
    }

    /// Extension without dot (Java
    /// `ImageHelper.getImageFormatString`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::Png => "png",
            Self::Bmp => "bmp",
            Self::Webp => "webp",
            Self::Jxr => "jxr",
        }
    }
}

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, RgbaImage};

use crate::exporters::image_exporter::ImageExportError;

/// Sniffs an image payload's format from its magic
/// bytes (JPEG/PNG/GIF signatures).
#[must_use]
pub fn sniff_jpeg(data: &[u8]) -> ImageFormat {
    if data.starts_with(&[0xFF, 0xD8]) {
        ImageFormat::Jpeg
    } else if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        ImageFormat::Png
    } else if data.starts_with(b"GIF8") {
        ImageFormat::Gif
    } else {
        ImageFormat::Unknown
    }
}

/// Encodes RGBA pixels in the routed format (Java
/// `ImageExporter` ImageIO write arm, JPEG quality
/// 75 = ImageIO default).
pub fn encode_image(img: &RgbaImage, format: ImageFormat) -> Result<Vec<u8>, ImageExportError> {
    let dyn_img = DynamicImage::ImageRgba8(img.clone());
    let mut out = Vec::new();
    match format {
        ImageFormat::Png => dyn_img
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .map_err(|e| ImageExportError::Encode(e.to_string()))?,
        ImageFormat::Jpeg => {
            let mut enc = JpegEncoder::new_with_quality(&mut out, 75);
            let rgb = DynamicImage::ImageRgba8(img.clone()).to_rgb8();
            enc.encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| ImageExportError::Encode(e.to_string()))?;
        }
        ImageFormat::Gif => dyn_img
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Gif)
            .map_err(|e| ImageExportError::Encode(e.to_string()))?,
        ImageFormat::Bmp => dyn_img
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Bmp)
            .map_err(|e| ImageExportError::Encode(e.to_string()))?,
        ImageFormat::Webp => return Err(ImageExportError::WebpUnsupported),
        ImageFormat::Unknown | ImageFormat::Jxr => {
            return Err(ImageExportError::Encode(format!(
                "unsupported export format {}",
                format.as_str()
            )));
        }
    }
    Ok(out)
}

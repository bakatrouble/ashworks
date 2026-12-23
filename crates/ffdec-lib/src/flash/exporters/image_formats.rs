// SPDX-License-Identifier: LGPL-3.0-or-later
//! Image encoding (Java `ImageFormat` enum lives in
//! `ffdec-swf::types::image_format`; the ImageIO
//! write arm of `ImageExporter.java:134-145` stays
//! here). JPEG quality 75 matches the ImageIO
//! default (Java `ImageHelper.write`).

use image::{DynamicImage, RgbaImage};

use super::image_exporter::ImageExportError;
use image::codecs::jpeg::JpegEncoder;

pub use ffdec_swf::types::image_format::{ImageFormat, sniff_jpeg};

pub(crate) fn encode_image(
    img: &RgbaImage,
    format: ImageFormat,
) -> Result<Vec<u8>, ImageExportError> {
    let dyn_img = DynamicImage::ImageRgba8(img.clone());
    let mut out = Vec::new();
    match format {
        ImageFormat::Png => dyn_img
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .map_err(|e| ImageExportError::Encode(e.to_string()))?,
        ImageFormat::Jpeg => {
            // ImageIO default quality 0.75 (ImageHelper.write).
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

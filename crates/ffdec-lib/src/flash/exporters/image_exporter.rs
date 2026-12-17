// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `ImageExporter.java`
//! (`flash/exporters/ImageExporter.java:52-220`) and the
//! `ImageFormat` enum (`flash/tags/enums/ImageFormat.java`).
//!
//! Java writes the original bytes verbatim when the export
//! format equals the original format, encodes BMP via
//! `BMPFile`, WEBP via the external WebPCodec, and everything
//! else via ImageIO. Rust equivalents: verbatim passthrough
//! for plain JPEG tags, `image` crate encoders for
//! PNG/JPEG/GIF/BMP. Documented deferrals: WEBP (no encoder
//! in the workspace `image` feature set — the Java side uses
//! a native codec jar), the separate-alpha `.alpha.png`
//! sidecar is ported, and `JpegFixer` repair is replaced by
//! verbatim bytes (see `image_pixel_data` docs). JPEG encode
//! quality: Java ImageIO defaults to 0.75; the `image` crate
//! gets quality 75 to match.

use image::{DynamicImage, RgbaImage};

use crate::flash::tags::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
use crate::flash::tags::define_bits_jpeg3_tag::DefineBitsJpeg3Tag;
use crate::flash::tags::define_bits_jpeg4_tag::DefineBitsJpeg4Tag;
use crate::flash::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
use crate::flash::tags::define_bits_lossless2_tag::DefineBitsLossless2Tag;
use crate::flash::tags::define_bits_tag::DefineBitsTag;

use super::exported_file::{ExportedFile, character_export_file_name, make_file_name};
use super::image_pixel_data::{self, ImagePixelError};
use super::modes::image_export_mode::ImageExportMode;

/// Image format (Java `flash/tags/enums/ImageFormat`).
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

/// An exportable image tag (Java `ImageTag` implementors
/// covered here; profile images are separate seams).
#[derive(Debug, Clone, Copy)]
pub enum ImageTagRef<'a> {
    /// `DefineBits` (JPEG v1, optional external tables).
    DefineBits(&'a DefineBitsTag),
    /// `DefineBitsJpeg2`.
    DefineBitsJpeg2(&'a DefineBitsJpeg2Tag),
    /// `DefineBitsJpeg3` (JPEG + zlib alpha).
    DefineBitsJpeg3(&'a DefineBitsJpeg3Tag),
    /// `DefineBitsJpeg4` (JPEG + zlib alpha + deblock).
    DefineBitsJpeg4(&'a DefineBitsJpeg4Tag),
    /// `DefineBitsLossless`.
    DefineBitsLossless(&'a DefineBitsLosslessTag),
    /// `DefineBitsLossless2`.
    DefineBitsLossless2(&'a DefineBitsLossless2Tag),
}

/// Failure modes of [`export_image`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageExportError {
    /// Pixel extraction failed.
    #[error("pixel extraction failed: {0}")]
    Pixels(#[from] ImagePixelError),
    /// Encoding failed.
    #[error("image encode failed: {0}")]
    Encode(String),
    /// WEBP export needs a WebP encoder (not in workspace).
    #[error("webp export is not available (no WebP encoder in workspace)")]
    WebpUnsupported,
}

impl ImageTagRef<'_> {
    /// Character id.
    #[must_use]
    pub fn character_id(&self) -> i32 {
        match self {
            Self::DefineBits(t) => t.character_id,
            Self::DefineBitsJpeg2(t) => t.character_id,
            Self::DefineBitsJpeg3(t) => t.character_id,
            Self::DefineBitsJpeg4(t) => t.character_id,
            Self::DefineBitsLossless(t) => t.character_id,
            Self::DefineBitsLossless2(t) => t.character_id,
        }
    }

    /// Separate alpha channel present (Java
    /// `HasSeparateAlphaChannel.hasAlphaChannel()`).
    #[must_use]
    pub fn has_separate_alpha(&self) -> bool {
        match self {
            Self::DefineBitsJpeg3(t) => !t.bitmap_alpha_data.get_range_data().is_empty(),
            Self::DefineBitsJpeg4(t) => !t.bitmap_alpha_data.get_range_data().is_empty(),
            _ => false,
        }
    }

    /// Original format (Java `getOriginalImageFormat()`:
    /// JPEG tags sniff the stream, lossless is PNG).
    #[must_use]
    pub fn original_format(&self) -> ImageFormat {
        match self {
            Self::DefineBitsLossless(_) | Self::DefineBitsLossless2(_) => ImageFormat::Png,
            Self::DefineBits(_) => ImageFormat::Jpeg,
            Self::DefineBitsJpeg2(t) => sniff_jpeg(&t.image_data.get_range_data()),
            Self::DefineBitsJpeg3(t) => sniff_jpeg(&t.image_data.get_range_data()),
            Self::DefineBitsJpeg4(t) => sniff_jpeg(&t.image_data.get_range_data()),
        }
    }

    /// Export format routing (Java `getExportFormat`,
    /// `ImageExporter.java:56-79`).
    #[must_use]
    pub fn export_format(&self, mode: ImageExportMode) -> ImageFormat {
        let mut format = self.original_format();
        let has_alpha = self.has_separate_alpha();
        if mode == ImageExportMode::PngGifJpeg && has_alpha {
            format = ImageFormat::Png;
        }
        if mode == ImageExportMode::Png {
            format = ImageFormat::Png;
        }
        if mode == ImageExportMode::Jpeg {
            format = ImageFormat::Jpeg;
        }
        if mode == ImageExportMode::Bmp {
            format = ImageFormat::Bmp;
        }
        if mode == ImageExportMode::Webp {
            format = ImageFormat::Webp;
        }
        format
    }

    /// Verbatim original JPEG bytes for the passthrough arm
    /// (Java `getImageData()`; `None` when the tag has a
    /// separate alpha channel or is lossless).
    fn passthrough_jpeg(&self) -> Option<Vec<u8>> {
        match self {
            Self::DefineBits(t) => Some(t.jpeg_data.get_range_data()),
            Self::DefineBitsJpeg2(t) => Some(t.image_data.get_range_data()),
            Self::DefineBitsJpeg3(t) if t.bitmap_alpha_data.get_range_data().is_empty() => {
                Some(t.image_data.get_range_data())
            }
            Self::DefineBitsJpeg4(t) if t.bitmap_alpha_data.get_range_data().is_empty() => {
                Some(t.image_data.get_range_data())
            }
            _ => None,
        }
    }

    /// Decoded RGBA pixels (Java `getImageCached()`).
    pub fn pixels(&self, jpeg_tables: Option<&[u8]>) -> Result<RgbaImage, ImagePixelError> {
        match self {
            Self::DefineBits(t) => {
                image_pixel_data::decode_jpeg(&t.jpeg_data.get_range_data(), jpeg_tables)
            }
            Self::DefineBitsJpeg2(t) => {
                image_pixel_data::decode_jpeg(&t.image_data.get_range_data(), jpeg_tables)
            }
            Self::DefineBitsJpeg3(t) => {
                let img =
                    image_pixel_data::decode_jpeg(&t.image_data.get_range_data(), jpeg_tables)?;
                let alpha = t.bitmap_alpha_data.get_range_data();
                if alpha.is_empty() {
                    // Java applies a full-alpha channel when absent.
                    Ok(img)
                } else {
                    image_pixel_data::apply_alpha(img, &alpha)
                }
            }
            Self::DefineBitsJpeg4(t) => {
                let img =
                    image_pixel_data::decode_jpeg(&t.image_data.get_range_data(), jpeg_tables)?;
                let alpha = t.bitmap_alpha_data.get_range_data();
                if alpha.is_empty() {
                    Ok(img)
                } else {
                    image_pixel_data::apply_alpha(img, &alpha)
                }
            }
            Self::DefineBitsLossless(t) => image_pixel_data::decode_lossless(
                t.bitmap_format,
                t.bitmap_width,
                t.bitmap_height,
                t.bitmap_color_table_size,
                &t.zlib_bitmap_data.get_range_data(),
                false,
            ),
            Self::DefineBitsLossless2(t) => image_pixel_data::decode_lossless(
                t.bitmap_format,
                t.bitmap_width,
                t.bitmap_height,
                t.bitmap_color_table_size,
                &t.zlib_bitmap_data.get_range_data(),
                true,
            ),
        }
    }

    /// Separate alpha bytes (Java `getImageAlpha`, JPEG3/4).
    fn separate_alpha(&self) -> Option<Vec<u8>> {
        let raw = match self {
            Self::DefineBitsJpeg3(t) => t.bitmap_alpha_data.get_range_data(),
            Self::DefineBitsJpeg4(t) => t.bitmap_alpha_data.get_range_data(),
            _ => return None,
        };
        if raw.is_empty() {
            None
        } else {
            image_pixel_data::apply_alpha_bytes(&raw).ok()
        }
    }
}

fn sniff_jpeg(data: &[u8]) -> ImageFormat {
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

fn encode(img: &RgbaImage, format: ImageFormat) -> Result<Vec<u8>, ImageExportError> {
    let dyn_img = DynamicImage::ImageRgba8(img.clone());
    let mut out = Vec::new();
    match format {
        ImageFormat::Png => dyn_img
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .map_err(|e| ImageExportError::Encode(e.to_string()))?,
        ImageFormat::Jpeg => {
            // ImageIO default quality 0.75 (ImageHelper.write).
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 75);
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

/// Export one image (Java `exportImages` per-tag core,
/// `ImageExporter.java:120-174`): main file in the routed
/// format (verbatim JPEG passthrough when formats match),
/// plus the `.alpha.png` sidecar in `PNG_GIF_JPEG_ALPHA`
/// mode. `use_class_names_only` mirrors the Java
/// configuration flag with raw class names (see module docs).
#[allow(
    clippy::too_many_lines,
    reason = "single Java method port (exportImages per-tag core)"
)]
pub fn export_image(
    tag: &ImageTagRef<'_>,
    mode: ImageExportMode,
    jpeg_tables: Option<&[u8]>,
    character_export_name: Option<&str>,
    class_names: &[String],
    use_class_names_only: bool,
) -> Result<Vec<ExportedFile>, ImageExportError> {
    let format = tag.export_format(mode);
    let original = tag.original_format();
    let stem = character_export_file_name(tag.character_id(), character_export_name, class_names);

    let data = if format == original {
        match tag.passthrough_jpeg() {
            Some(bytes) => bytes,
            None => encode(&tag.pixels(jpeg_tables)?, format)?,
        }
    } else if format == ImageFormat::Bmp {
        encode(&tag.pixels(jpeg_tables)?, format)?
    } else if format == ImageFormat::Webp {
        return Err(ImageExportError::WebpUnsupported);
    } else {
        encode(&tag.pixels(jpeg_tables)?, format)?
    };

    let main_name = make_file_name(&format!("{stem}{}", format.extension()));
    let mut ret = Vec::new();

    // Separate-alpha sidecar (Java lines 147-174).
    let mut alpha_file: Option<ExportedFile> = None;
    if mode == ImageExportMode::PngGifJpegAlpha
        && tag.has_separate_alpha()
        && let Some(alpha) = tag.separate_alpha()
    {
        let img = tag.pixels(jpeg_tables)?;
        let (w, h) = (img.width(), img.height());
        let mut gray = RgbaImage::new(w, h);
        for (i, px) in gray.pixels_mut().enumerate() {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            if let Some(a) = alpha.get(i) {
                px[3] = *a;
            }
        }
        alpha_file = Some(ExportedFile {
            file_name: make_file_name(&format!("{stem}.alpha.png")),
            data: encode(&gray, ImageFormat::Png)?,
        });
    }

    if use_class_names_only && !class_names.is_empty() {
        for class_name in class_names {
            ret.push(ExportedFile {
                file_name: make_file_name(&format!("{}{}", class_name, format.extension())),
                data: data.clone(),
            });
            if let Some(alpha) = &alpha_file {
                ret.push(ExportedFile {
                    file_name: make_file_name(&format!("{class_name}.alpha.png")),
                    data: alpha.data.clone(),
                });
            }
        }
    } else {
        ret.push(ExportedFile {
            file_name: main_name,
            data,
        });
        if let Some(alpha) = alpha_file {
            ret.push(alpha);
        }
    }
    Ok(ret)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::{ImageFormat, ImageTagRef, export_image};
    use crate::flash::exporters::modes::image_export_mode::ImageExportMode;
    use crate::flash::helpers::byte_array_range::ByteArrayRange;
    use crate::flash::tags::define_bits_jpeg2_tag::DefineBitsJpeg2Tag;
    use crate::flash::tags::define_bits_lossless2_tag::DefineBitsLossless2Tag;
    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
        enc.write_all(data).expect("write");
        enc.finish().expect("finish")
    }

    fn tiny_jpeg() -> Vec<u8> {
        let mut buf = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new(&mut buf);
        let img = image::RgbImage::from_pixel(2, 1, image::Rgb([200, 10, 10]));
        enc.encode(img.as_raw(), 2, 1, image::ExtendedColorType::Rgb8)
            .expect("encode");
        buf
    }

    #[test]
    fn jpeg_passthrough_when_format_matches() {
        let mut t = DefineBitsJpeg2Tag::new();
        t.character_id = 4;
        let jpeg = tiny_jpeg();
        t.image_data = ByteArrayRange::new(jpeg.clone().into());
        let tag = ImageTagRef::DefineBitsJpeg2(&t);
        // PNG_GIF_JPEG mode with JPEG original: export stays JPEG.
        let out = export_image(&tag, ImageExportMode::PngGifJpeg, None, None, &[], false)
            .expect("export");
        assert_eq!(out[0].file_name, "4.jpg");
        assert_eq!(out[0].data, jpeg);
    }

    #[test]
    fn png_mode_reencodes_lossless2() {
        let mut t = DefineBitsLossless2Tag::new();
        t.character_id = 8;
        t.bitmap_format = 5;
        t.bitmap_width = 1;
        t.bitmap_height = 1;
        t.zlib_bitmap_data = ByteArrayRange::new(zlib(&[255, 1, 2, 3]).into());
        let tag = ImageTagRef::DefineBitsLossless2(&t);
        assert_eq!(tag.export_format(ImageExportMode::Png), ImageFormat::Png);
        let out = export_image(&tag, ImageExportMode::Png, None, None, &[], false).expect("export");
        assert_eq!(out[0].file_name, "8.png");
        assert!(out[0].data.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    fn webp_mode_is_named_unsupported() {
        let mut t = DefineBitsJpeg2Tag::new();
        t.image_data = ByteArrayRange::new(tiny_jpeg().into());
        let tag = ImageTagRef::DefineBitsJpeg2(&t);
        assert!(export_image(&tag, ImageExportMode::Webp, None, None, &[], false).is_err());
    }
}

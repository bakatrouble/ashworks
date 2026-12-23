// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ImageExportMode.java`
//! (`flash/exporters/modes/ImageExportMode.java`).

use std::fmt;

/// Export mode (Java `ImageExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageExportMode {
    /// (Java `PNG_GIF_JPEG`).
    PngGifJpeg,
    /// (Java `PNG`).
    Png,
    /// (Java `JPEG`).
    Jpeg,
    /// (Java `BMP`).
    Bmp,
    /// (Java `PNG_GIF_JPEG_ALPHA`).
    PngGifJpegAlpha,
    /// (Java `WEBP`).
    Webp,
}

impl fmt::Display for ImageExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PngGifJpeg => "PNG_GIF_JPEG",
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Bmp => "BMP",
            Self::PngGifJpegAlpha => "PNG_GIF_JPEG_ALPHA",
            Self::Webp => "WEBP",
        })
    }
}

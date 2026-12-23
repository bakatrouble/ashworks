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

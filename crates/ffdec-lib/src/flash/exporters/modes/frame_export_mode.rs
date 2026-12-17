// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `FrameExportMode.java`
//! (`flash/exporters/modes/FrameExportMode.java`).

use std::fmt;

/// Export mode (Java `FrameExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameExportMode {
    /// (Java `PNG`).
    Png,
    /// (Java `APNG`).
    Apng,
    /// (Java `GIF`).
    Gif,
    /// (Java `AVI`).
    Avi,
    /// (Java `SVG`).
    Svg,
    /// (Java `CANVAS`).
    Canvas,
    /// (Java `PDF`).
    Pdf,
    /// (Java `BMP`).
    Bmp,
    /// (Java `WEBP`).
    Webp,
    /// (Java `WEBP_ANIMATED`).
    WebpAnimated,
    /// (Java `AS3`).
    As3,
    /// (Java `SWF`).
    Swf,
}

impl fmt::Display for FrameExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Png => "PNG",
            Self::Apng => "APNG",
            Self::Gif => "GIF",
            Self::Avi => "AVI",
            Self::Svg => "SVG",
            Self::Canvas => "CANVAS",
            Self::Pdf => "PDF",
            Self::Bmp => "BMP",
            Self::Webp => "WEBP",
            Self::WebpAnimated => "WEBP_ANIMATED",
            Self::As3 => "AS3",
            Self::Swf => "SWF",
        })
    }
}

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

#[cfg(test)]
mod tests {
    use super::FrameExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(FrameExportMode::Png.to_string(), "PNG");
        assert_eq!(FrameExportMode::Apng.to_string(), "APNG");
        assert_eq!(FrameExportMode::Gif.to_string(), "GIF");
        assert_eq!(FrameExportMode::Avi.to_string(), "AVI");
        assert_eq!(FrameExportMode::Svg.to_string(), "SVG");
        assert_eq!(FrameExportMode::Canvas.to_string(), "CANVAS");
        assert_eq!(FrameExportMode::Pdf.to_string(), "PDF");
        assert_eq!(FrameExportMode::Bmp.to_string(), "BMP");
        assert_eq!(FrameExportMode::Webp.to_string(), "WEBP");
        assert_eq!(FrameExportMode::WebpAnimated.to_string(), "WEBP_ANIMATED");
        assert_eq!(FrameExportMode::As3.to_string(), "AS3");
        assert_eq!(FrameExportMode::Swf.to_string(), "SWF");
    }
}

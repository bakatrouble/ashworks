// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `SpriteExportMode.java`
//! (`flash/exporters/modes/SpriteExportMode.java`).

use std::fmt;

/// Export mode (Java `SpriteExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpriteExportMode {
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

impl fmt::Display for SpriteExportMode {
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
    use super::SpriteExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(SpriteExportMode::Png.to_string(), "PNG");
        assert_eq!(SpriteExportMode::Apng.to_string(), "APNG");
        assert_eq!(SpriteExportMode::Gif.to_string(), "GIF");
        assert_eq!(SpriteExportMode::Avi.to_string(), "AVI");
        assert_eq!(SpriteExportMode::Svg.to_string(), "SVG");
        assert_eq!(SpriteExportMode::Canvas.to_string(), "CANVAS");
        assert_eq!(SpriteExportMode::Pdf.to_string(), "PDF");
        assert_eq!(SpriteExportMode::Bmp.to_string(), "BMP");
        assert_eq!(SpriteExportMode::Webp.to_string(), "WEBP");
        assert_eq!(SpriteExportMode::WebpAnimated.to_string(), "WEBP_ANIMATED");
        assert_eq!(SpriteExportMode::As3.to_string(), "AS3");
        assert_eq!(SpriteExportMode::Swf.to_string(), "SWF");
    }
}

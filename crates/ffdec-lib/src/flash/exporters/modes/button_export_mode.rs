// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ButtonExportMode.java`
//! (`flash/exporters/modes/ButtonExportMode.java`).

use std::fmt;

/// Export mode (Java `ButtonExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonExportMode {
    /// (Java `PNG`).
    Png,
    /// (Java `SVG`).
    Svg,
    /// (Java `SVG_COMBINED`).
    SvgCombined,
    /// (Java `BMP`).
    Bmp,
    /// (Java `WEBP`).
    Webp,
    /// (Java `SWF`).
    Swf,
}

impl fmt::Display for ButtonExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Png => "PNG",
            Self::Svg => "SVG",
            Self::SvgCombined => "SVG_COMBINED",
            Self::Bmp => "BMP",
            Self::Webp => "WEBP",
            Self::Swf => "SWF",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ButtonExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(ButtonExportMode::Png.to_string(), "PNG");
        assert_eq!(ButtonExportMode::Svg.to_string(), "SVG");
        assert_eq!(ButtonExportMode::SvgCombined.to_string(), "SVG_COMBINED");
        assert_eq!(ButtonExportMode::Bmp.to_string(), "BMP");
        assert_eq!(ButtonExportMode::Webp.to_string(), "WEBP");
        assert_eq!(ButtonExportMode::Swf.to_string(), "SWF");
    }
}

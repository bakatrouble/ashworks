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

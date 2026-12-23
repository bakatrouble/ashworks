// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ShapeExportMode.java`
//! (`flash/exporters/modes/ShapeExportMode.java`).

use std::fmt;

/// Export mode (Java `ShapeExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapeExportMode {
    /// (Java `SVG`).
    Svg,
    /// (Java `PNG`).
    Png,
    /// (Java `CANVAS`).
    Canvas,
    /// (Java `BMP`).
    Bmp,
    /// (Java `WEBP`).
    Webp,
    /// (Java `AS3`).
    As3,
    /// (Java `SWF`).
    Swf,
}

impl fmt::Display for ShapeExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Svg => "SVG",
            Self::Png => "PNG",
            Self::Canvas => "CANVAS",
            Self::Bmp => "BMP",
            Self::Webp => "WEBP",
            Self::As3 => "AS3",
            Self::Swf => "SWF",
        })
    }
}

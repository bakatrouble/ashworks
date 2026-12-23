// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `TextExportMode.java`
//! (`flash/exporters/modes/TextExportMode.java`).

use std::fmt;

/// Export mode (Java `TextExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextExportMode {
    /// (Java `PLAIN`).
    Plain,
    /// (Java `FORMATTED`).
    Formatted,
    /// (Java `SVG`).
    Svg,
}

impl fmt::Display for TextExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Plain => "PLAIN",
            Self::Formatted => "FORMATTED",
            Self::Svg => "SVG",
        })
    }
}

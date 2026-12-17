// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `FontExportMode.java`
//! (`flash/exporters/modes/FontExportMode.java`).

use std::fmt;

/// Export mode (Java `FontExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FontExportMode {
    /// (Java `TTF`).
    Ttf,
    /// (Java `WOFF`).
    Woff,
}

impl fmt::Display for FontExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ttf => "TTF",
            Self::Woff => "WOFF",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::FontExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(FontExportMode::Ttf.to_string(), "TTF");
        assert_eq!(FontExportMode::Woff.to_string(), "WOFF");
    }
}

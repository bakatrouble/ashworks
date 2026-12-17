// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `MovieExportMode.java`
//! (`flash/exporters/modes/MovieExportMode.java`).

use std::fmt;

/// Export mode (Java `MovieExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MovieExportMode {
    /// (Java `FLV`).
    Flv,
}

impl fmt::Display for MovieExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Flv => "FLV",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::MovieExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(MovieExportMode::Flv.to_string(), "FLV");
    }
}

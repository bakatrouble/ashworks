// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `BinaryDataExportMode.java`
//! (`flash/exporters/modes/BinaryDataExportMode.java`).

use std::fmt;

/// Export mode (Java `BinaryDataExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryDataExportMode {
    /// (Java `RAW`).
    Raw,
}

impl fmt::Display for BinaryDataExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Raw => "RAW",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::BinaryDataExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(BinaryDataExportMode::Raw.to_string(), "RAW");
    }
}

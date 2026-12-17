// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `SymbolClassExportMode.java`
//! (`flash/exporters/modes/SymbolClassExportMode.java`).

use std::fmt;

/// Export mode (Java `SymbolClassExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolClassExportMode {
    /// (Java `CSV`).
    Csv,
}

impl fmt::Display for SymbolClassExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Csv => "CSV",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::SymbolClassExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(SymbolClassExportMode::Csv.to_string(), "CSV");
    }
}

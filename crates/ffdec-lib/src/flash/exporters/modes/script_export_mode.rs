// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ScriptExportMode.java`
//! (`flash/exporters/modes/ScriptExportMode.java`).

use std::fmt;

/// Export mode (Java `ScriptExportMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScriptExportMode {
    /// (Java `AS`).
    As,
    /// (Java `PCODE`).
    Pcode,
    /// (Java `PCODE_HEX`).
    PcodeHex,
    /// (Java `PCODE_GRAPHVIZ`).
    PcodeGraphviz,
    /// (Java `HEX`).
    Hex,
    /// (Java `CONSTANTS`).
    Constants,
    /// (Java `AS_METHOD_STUBS`).
    AsMethodStubs,
}

impl fmt::Display for ScriptExportMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::As => "AS",
            Self::Pcode => "PCODE",
            Self::PcodeHex => "PCODE_HEX",
            Self::PcodeGraphviz => "PCODE_GRAPHVIZ",
            Self::Hex => "HEX",
            Self::Constants => "CONSTANTS",
            Self::AsMethodStubs => "AS_METHOD_STUBS",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ScriptExportMode;

    #[test]
    fn java_names_round_trip() {
        assert_eq!(ScriptExportMode::As.to_string(), "AS");
        assert_eq!(ScriptExportMode::Pcode.to_string(), "PCODE");
        assert_eq!(ScriptExportMode::PcodeHex.to_string(), "PCODE_HEX");
        assert_eq!(
            ScriptExportMode::PcodeGraphviz.to_string(),
            "PCODE_GRAPHVIZ"
        );
        assert_eq!(ScriptExportMode::Hex.to_string(), "HEX");
        assert_eq!(ScriptExportMode::Constants.to_string(), "CONSTANTS");
        assert_eq!(
            ScriptExportMode::AsMethodStubs.to_string(),
            "AS_METHOD_STUBS"
        );
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `SymbolClassExportSettings.java`
//! (`flash/exporters/settings/SymbolClassExportSettings.java`).

use crate::flash::exporters::modes::symbol_class_export_mode::SymbolClassExportMode;

/// Export settings (Java `SymbolClassExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolClassExportSettings {
    /// (Java `mode`).
    pub mode: SymbolClassExportMode,
}

impl SymbolClassExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "symbolClass";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: SymbolClassExportMode) -> Self {
        Self { mode }
    }
}

#[cfg(test)]
mod tests {
    use super::SymbolClassExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(SymbolClassExportSettings::EXPORT_FOLDER_NAME, "symbolClass");
    }
}

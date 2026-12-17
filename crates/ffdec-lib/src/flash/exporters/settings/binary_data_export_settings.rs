// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `BinaryDataExportSettings.java`
//! (`flash/exporters/settings/BinaryDataExportSettings.java`).

use crate::flash::exporters::modes::binary_data_export_mode::BinaryDataExportMode;

/// Export settings (Java `BinaryDataExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct BinaryDataExportSettings {
    /// (Java `mode`).
    pub mode: BinaryDataExportMode,
}

impl BinaryDataExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "binaryData";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: BinaryDataExportMode) -> Self {
        Self { mode }
    }
}

#[cfg(test)]
mod tests {
    use super::BinaryDataExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(BinaryDataExportSettings::EXPORT_FOLDER_NAME, "binaryData");
    }
}

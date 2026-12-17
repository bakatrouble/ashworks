// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `TextExportSettings.java`
//! (`flash/exporters/settings/TextExportSettings.java`).

use crate::flash::exporters::modes::text_export_mode::TextExportMode;

/// Export settings (Java `TextExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextExportSettings {
    /// (Java `mode`).
    pub mode: TextExportMode,
    /// (Java `singleFile`).
    pub single_file: bool,
    /// (Java `zoom`).
    pub zoom: f64,
}

impl TextExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "texts";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: TextExportMode, single_file: bool, zoom: f64) -> Self {
        Self {
            mode,
            single_file,
            zoom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TextExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(TextExportSettings::EXPORT_FOLDER_NAME, "texts");
    }
}

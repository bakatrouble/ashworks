// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `FontExportSettings.java`
//! (`flash/exporters/settings/FontExportSettings.java`).

use crate::flash::exporters::modes::font_export_mode::FontExportMode;

/// Export settings (Java `FontExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct FontExportSettings {
    /// (Java `mode`).
    pub mode: FontExportMode,
}

impl FontExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "fonts";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: FontExportMode) -> Self {
        Self { mode }
    }
}

#[cfg(test)]
mod tests {
    use super::FontExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(FontExportSettings::EXPORT_FOLDER_NAME, "fonts");
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ButtonExportSettings.java`
//! (`flash/exporters/settings/ButtonExportSettings.java`).

use crate::flash::exporters::modes::button_export_mode::ButtonExportMode;

/// Export settings (Java `ButtonExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct ButtonExportSettings {
    /// (Java `mode`).
    pub mode: ButtonExportMode,
    /// (Java `zoom`).
    pub zoom: f64,
    /// (Java `aaScale`).
    pub aa_scale: i32,
}

impl ButtonExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "buttons";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: ButtonExportMode, zoom: f64, aa_scale: i32) -> Self {
        Self {
            mode,
            zoom,
            aa_scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ButtonExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(ButtonExportSettings::EXPORT_FOLDER_NAME, "buttons");
    }
}

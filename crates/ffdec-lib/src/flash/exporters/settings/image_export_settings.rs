// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ImageExportSettings.java`
//! (`flash/exporters/settings/ImageExportSettings.java`).

use crate::flash::exporters::modes::image_export_mode::ImageExportMode;

/// Export settings (Java `ImageExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageExportSettings {
    /// (Java `mode`).
    pub mode: ImageExportMode,
}

impl ImageExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "images";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: ImageExportMode) -> Self {
        Self { mode }
    }
}

#[cfg(test)]
mod tests {
    use super::ImageExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(ImageExportSettings::EXPORT_FOLDER_NAME, "images");
    }
}

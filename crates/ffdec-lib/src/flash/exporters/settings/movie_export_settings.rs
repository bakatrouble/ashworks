// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `MovieExportSettings.java`
//! (`flash/exporters/settings/MovieExportSettings.java`).

use crate::flash::exporters::modes::movie_export_mode::MovieExportMode;

/// Export settings (Java `MovieExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct MovieExportSettings {
    /// (Java `mode`).
    pub mode: MovieExportMode,
}

impl MovieExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "movies";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: MovieExportMode) -> Self {
        Self { mode }
    }
}

#[cfg(test)]
mod tests {
    use super::MovieExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(MovieExportSettings::EXPORT_FOLDER_NAME, "movies");
    }
}

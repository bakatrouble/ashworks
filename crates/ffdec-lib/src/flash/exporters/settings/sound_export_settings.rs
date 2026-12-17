// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `SoundExportSettings.java`
//! (`flash/exporters/settings/SoundExportSettings.java`).

use crate::flash::exporters::modes::sound_export_mode::SoundExportMode;

/// Export settings (Java `SoundExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct SoundExportSettings {
    /// (Java `mode`).
    pub mode: SoundExportMode,
}

impl SoundExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "sounds";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: SoundExportMode) -> Self {
        Self { mode }
    }
}

#[cfg(test)]
mod tests {
    use super::SoundExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(SoundExportSettings::EXPORT_FOLDER_NAME, "sounds");
    }
}

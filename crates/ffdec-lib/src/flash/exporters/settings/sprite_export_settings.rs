// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `SpriteExportSettings.java`
//! (`flash/exporters/settings/SpriteExportSettings.java`).

use crate::flash::exporters::modes::sprite_export_mode::SpriteExportMode;

/// Export settings (Java `SpriteExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteExportSettings {
    /// (Java `mode`).
    pub mode: SpriteExportMode,
    /// (Java `zoom`).
    pub zoom: f64,
    /// (Java `aaScale`).
    pub aa_scale: i32,
}

impl SpriteExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "sprites";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: SpriteExportMode, zoom: f64, aa_scale: i32) -> Self {
        Self {
            mode,
            zoom,
            aa_scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SpriteExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(SpriteExportSettings::EXPORT_FOLDER_NAME, "sprites");
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `FrameExportSettings.java`
//! (`flash/exporters/settings/FrameExportSettings.java`).

use crate::flash::exporters::modes::frame_export_mode::FrameExportMode;

/// Export settings (Java `FrameExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameExportSettings {
    /// (Java `mode`).
    pub mode: FrameExportMode,
    /// (Java `zoom`).
    pub zoom: f64,
    /// (Java `transparentBackground`).
    pub transparent_background: bool,
    /// (Java `aaScale`).
    pub aa_scale: i32,
}

impl FrameExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "frames";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(
        mode: FrameExportMode,
        zoom: f64,
        transparent_background: bool,
        aa_scale: i32,
    ) -> Self {
        Self {
            mode,
            zoom,
            transparent_background,
            aa_scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FrameExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(FrameExportSettings::EXPORT_FOLDER_NAME, "frames");
    }
}

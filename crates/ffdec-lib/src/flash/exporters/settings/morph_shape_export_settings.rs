// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `MorphShapeExportSettings.java`
//! (`flash/exporters/settings/MorphShapeExportSettings.java`).

use crate::flash::exporters::modes::morph_shape_export_mode::MorphShapeExportMode;

/// Export settings (Java `MorphShapeExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct MorphShapeExportSettings {
    /// (Java `mode`).
    pub mode: MorphShapeExportMode,
    /// (Java `zoom`).
    pub zoom: f64,
    /// (Java `aaScale`).
    pub aa_scale: i32,
    /// (Java `duration`).
    pub duration: Option<f64>,
    /// (Java `numberOfFrames`).
    pub number_of_frames: Option<i32>,
}

impl MorphShapeExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "morphshapes";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(
        mode: MorphShapeExportMode,
        zoom: f64,
        aa_scale: i32,
        duration: Option<f64>,
        number_of_frames: Option<i32>,
    ) -> Self {
        Self {
            mode,
            zoom,
            aa_scale,
            duration,
            number_of_frames,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MorphShapeExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(MorphShapeExportSettings::EXPORT_FOLDER_NAME, "morphshapes");
    }
}

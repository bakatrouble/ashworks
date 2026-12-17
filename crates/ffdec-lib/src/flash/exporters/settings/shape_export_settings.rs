// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ShapeExportSettings.java`
//! (`flash/exporters/settings/ShapeExportSettings.java`).

use crate::flash::exporters::modes::shape_export_mode::ShapeExportMode;

/// Export settings (Java `ShapeExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeExportSettings {
    /// (Java `mode`).
    pub mode: ShapeExportMode,
    /// (Java `zoom`).
    pub zoom: f64,
}

impl ShapeExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "shapes";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: ShapeExportMode, zoom: f64) -> Self {
        Self { mode, zoom }
    }
}

#[cfg(test)]
mod tests {
    use super::ShapeExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(ShapeExportSettings::EXPORT_FOLDER_NAME, "shapes");
    }
}

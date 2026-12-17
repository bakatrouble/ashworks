// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `Font4ExportSettings.java`
//! (`flash/exporters/settings/Font4ExportSettings.java`).

use crate::flash::exporters::modes::font4_export_mode::Font4ExportMode;

/// Export settings (Java `Font4ExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct Font4ExportSettings {
    /// (Java `mode`).
    pub mode: Font4ExportMode,
}

impl Font4ExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "fonts";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(mode: Font4ExportMode) -> Self {
        Self { mode }
    }
}

#[cfg(test)]
mod tests {
    use super::Font4ExportSettings;

    #[test]
    fn export_folder_name() {
        assert_eq!(Font4ExportSettings::EXPORT_FOLDER_NAME, "fonts");
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `XmlSwfExportSettings.java`
//! (`flash/exporters/settings/XmlSwfExportSettings.java`).

use crate::flash::exporters::modes::image_export_mode::ImageExportMode;
use crate::flash::exporters::modes::script_export_mode::ScriptExportMode;
use crate::flash::exporters::modes::sound_export_mode::SoundExportMode;

/// Export settings (Java `XmlSwfExportSettings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XmlSwfExportSettings {
    /// (Java `as12ExportMode`).
    pub as12_export_mode: ScriptExportMode,
    /// (Java `imageExportMode`).
    pub image_export_mode: ImageExportMode,
    /// (Java `defineSoundExportMode`).
    pub define_sound_export_mode: SoundExportMode,
}

impl XmlSwfExportSettings {
    /// New settings (Java constructor).
    #[must_use]
    pub fn new(
        as12_export_mode: ScriptExportMode,
        image_export_mode: ImageExportMode,
        define_sound_export_mode: SoundExportMode,
    ) -> Self {
        Self {
            as12_export_mode,
            image_export_mode,
            define_sound_export_mode,
        }
    }
}

// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flag accessors of `BatchPackSettings` (split
//! of `batch_settings.rs` for the layout limit).

use super::batch_settings::BatchPackSettings;

impl BatchPackSettings {
    pub const IGNORE_FRAME_SCRIPTS_FLAG: u32 = 1 << 0;
    pub const IGNORE_ACCESSIBILITY_FLAG: u32 = 1 << 1;
    pub const EXPORT_EMBED_FLAG: u32 = 1 << 2;
    pub const EXPORT_EMBED_FLA_MODE_FLAG: u32 = 1 << 3;
    pub const INCLUDE_ALL_CLASSES_FLAG: u32 = 1 << 4;
    pub const HEURISTIC_LOCAL_NAMES_FLAG: u32 = 1 << 5;

    /// Java `ignoreFrameScripts`.
    #[must_use]
    pub const fn ignore_frame_scripts(&self) -> bool {
        self.flags & Self::IGNORE_FRAME_SCRIPTS_FLAG != 0
    }

    /// Sets the ignore-frame-scripts flag.
    pub fn set_ignore_frame_scripts(&mut self, on: bool) {
        if on {
            self.flags |= Self::IGNORE_FRAME_SCRIPTS_FLAG;
        } else {
            self.flags &= !Self::IGNORE_FRAME_SCRIPTS_FLAG;
        }
    }

    /// Java `ignoreAccessibility`.
    #[must_use]
    pub const fn ignore_accessibility(&self) -> bool {
        self.flags & Self::IGNORE_ACCESSIBILITY_FLAG != 0
    }

    /// Sets the ignore-accessibility flag.
    pub fn set_ignore_accessibility(&mut self, on: bool) {
        if on {
            self.flags |= Self::IGNORE_ACCESSIBILITY_FLAG;
        } else {
            self.flags &= !Self::IGNORE_ACCESSIBILITY_FLAG;
        }
    }

    /// Java `exportEmbed`.
    #[must_use]
    pub const fn export_embed(&self) -> bool {
        self.flags & Self::EXPORT_EMBED_FLAG != 0
    }

    /// Sets the export-embed flag.
    pub fn set_export_embed(&mut self, on: bool) {
        if on {
            self.flags |= Self::EXPORT_EMBED_FLAG;
        } else {
            self.flags &= !Self::EXPORT_EMBED_FLAG;
        }
    }

    /// Java `exportEmbedFlaMode`.
    #[must_use]
    pub const fn export_embed_fla_mode(&self) -> bool {
        self.flags & Self::EXPORT_EMBED_FLA_MODE_FLAG != 0
    }

    /// Sets the export-embed-FLA-mode flag.
    pub fn set_export_embed_fla_mode(&mut self, on: bool) {
        if on {
            self.flags |= Self::EXPORT_EMBED_FLA_MODE_FLAG;
        } else {
            self.flags &= !Self::EXPORT_EMBED_FLA_MODE_FLAG;
        }
    }

    /// Java `includeAllClasses` tail gate.
    #[must_use]
    pub const fn include_all_classes(&self) -> bool {
        self.flags & Self::INCLUDE_ALL_CLASSES_FLAG != 0
    }

    /// Sets the include-all-classes flag.
    pub fn set_include_all_classes(&mut self, on: bool) {
        if on {
            self.flags |= Self::INCLUDE_ALL_CLASSES_FLAG;
        } else {
            self.flags &= !Self::INCLUDE_ALL_CLASSES_FLAG;
        }
    }

    /// Heuristic local variable naming (port
    /// extension; default false).
    #[must_use]
    pub const fn heuristic_local_names(&self) -> bool {
        self.flags & Self::HEURISTIC_LOCAL_NAMES_FLAG != 0
    }

    /// Sets the heuristic-local-names flag.
    pub fn set_heuristic_local_names(&mut self, on: bool) {
        if on {
            self.flags |= Self::HEURISTIC_LOCAL_NAMES_FLAG;
        } else {
            self.flags &= !Self::HEURISTIC_LOCAL_NAMES_FLAG;
        }
    }
}

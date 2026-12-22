// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ScriptExportSettings.java`
//! (`flash/exporters/settings/ScriptExportSettings.java`).

use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use crate::flash::exporters::modes::script_export_mode::ScriptExportMode;

/// Boolean export-option bits for
/// [`ScriptExportSettings::new`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScriptExportFlags(u8);

impl ScriptExportFlags {
    pub const SINGLE_FILE: Self = Self(1 << 0);
    pub const IGNORE_FRAME_SCRIPTS: Self = Self(1 << 1);
    pub const IGNORE_ACCESSIBILITY: Self = Self(1 << 2);
    pub const EXPORT_EMBED: Self = Self(1 << 3);
    pub const EXPORT_EMBED_FLA_MODE: Self = Self(1 << 4);
    pub const RESAMPLE_WAV: Self = Self(1 << 5);
    pub const INCLUDE_ALL_CLASSES: Self = Self(1 << 6);
    pub const HEURISTIC_LOCAL_NAMES: Self = Self(1 << 7);

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for ScriptExportFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Export settings (Java `ScriptExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptExportSettings {
    /// (Java `mode`).
    pub mode: ScriptExportMode,
    /// Boolean export options (Java `singleFile`,
    /// `exportEmbed`, ...; see `ScriptExportFlags`).
    pub flags: ScriptExportFlags,
    /// (Java `assetsDir`).
    pub assets_dir: Option<String>,
    /// Pack-render thread count (port plumbing;
    /// Java shares the application thread pool).
    /// `0` selects auto (available parallelism
    /// all available cores in the exporter).
    pub threads: usize,
    /// Deobfuscation level (port
    /// extension over Java
    /// `Configuration.autoDeobfuscate`,
    /// `Configuration.java:91` default false;
    /// `None` keeps it off, flag-off output
    /// byte-identical). Seeds
    /// `ConvertData.deobfuscation_mode`
    /// (AS3) and the AS1/2 `ActionList` mode.
    pub deobfuscation_level: Option<DeobfuscationLevel>,
}

impl ScriptExportSettings {
    /// Export folder name (Java `EXPORT_FOLDER_NAME`).
    pub const EXPORT_FOLDER_NAME: &str = "scripts";

    /// New settings (Java constructor).
    #[must_use]
    pub fn new(
        mode: ScriptExportMode,
        flags: ScriptExportFlags,
        assets_dir: Option<String>,
    ) -> Self {
        Self {
            mode,
            flags,
            assets_dir,
            threads: 0,
            deobfuscation_level: None,
        }
    }

    /// Single-file export flag (Java `singleFile`).
    #[must_use]
    pub const fn single_file(&self) -> bool {
        self.flags.contains(ScriptExportFlags::SINGLE_FILE)
    }

    /// Sets the single-file flag.
    pub fn set_single_file(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::SINGLE_FILE.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::SINGLE_FILE.0;
        }
    }

    /// Ignore frame scripts flag (Java
    /// `ignoreFrameScripts`).
    #[must_use]
    pub const fn ignore_frame_scripts(&self) -> bool {
        self.flags.contains(ScriptExportFlags::IGNORE_FRAME_SCRIPTS)
    }

    /// Sets the ignore-frame-scripts flag.
    pub fn set_ignore_frame_scripts(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::IGNORE_FRAME_SCRIPTS.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::IGNORE_FRAME_SCRIPTS.0;
        }
    }

    /// Ignore accessibility flag (Java
    /// `ignoreAccessibility`).
    #[must_use]
    pub const fn ignore_accessibility(&self) -> bool {
        self.flags.contains(ScriptExportFlags::IGNORE_ACCESSIBILITY)
    }

    /// Sets the ignore-accessibility flag.
    pub fn set_ignore_accessibility(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::IGNORE_ACCESSIBILITY.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::IGNORE_ACCESSIBILITY.0;
        }
    }

    /// Export embed flag (Java `exportEmbed`).
    #[must_use]
    pub const fn export_embed(&self) -> bool {
        self.flags.contains(ScriptExportFlags::EXPORT_EMBED)
    }

    /// Sets the export-embed flag.
    pub fn set_export_embed(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::EXPORT_EMBED.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::EXPORT_EMBED.0;
        }
    }

    /// Export embed FLA mode flag (Java
    /// `exportEmbedFlaMode`).
    #[must_use]
    pub const fn export_embed_fla_mode(&self) -> bool {
        self.flags
            .contains(ScriptExportFlags::EXPORT_EMBED_FLA_MODE)
    }

    /// Sets the export-embed-FLA-mode flag.
    pub fn set_export_embed_fla_mode(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::EXPORT_EMBED_FLA_MODE.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::EXPORT_EMBED_FLA_MODE.0;
        }
    }

    /// Resample WAV flag (Java `resampleWav`).
    #[must_use]
    pub const fn resample_wav(&self) -> bool {
        self.flags.contains(ScriptExportFlags::RESAMPLE_WAV)
    }

    /// Sets the resample-WAV flag.
    pub fn set_resample_wav(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::RESAMPLE_WAV.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::RESAMPLE_WAV.0;
        }
    }

    /// Include all classes flag (Java
    /// `includeAllClasses`).
    #[must_use]
    pub const fn include_all_classes(&self) -> bool {
        self.flags.contains(ScriptExportFlags::INCLUDE_ALL_CLASSES)
    }

    /// Sets the include-all-classes flag.
    pub fn set_include_all_classes(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::INCLUDE_ALL_CLASSES.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::INCLUDE_ALL_CLASSES.0;
        }
    }

    /// Heuristic local variable naming (port
    /// extension; default false).
    #[must_use]
    pub const fn heuristic_local_names(&self) -> bool {
        self.flags
            .contains(ScriptExportFlags::HEURISTIC_LOCAL_NAMES)
    }

    /// Sets the heuristic-local-names flag.
    pub fn set_heuristic_local_names(&mut self, on: bool) {
        if on {
            self.flags.0 |= ScriptExportFlags::HEURISTIC_LOCAL_NAMES.0;
        } else {
            self.flags.0 &= !ScriptExportFlags::HEURISTIC_LOCAL_NAMES.0;
        }
    }
}

impl ScriptExportSettings {
    /// Export file extension for the mode (Java
    /// `getFileExtension`, ScriptExportSettings.java:140-157).
    #[must_use]
    pub fn file_extension(&self) -> &'static str {
        match self.mode {
            ScriptExportMode::As | ScriptExportMode::AsMethodStubs => ".as",
            ScriptExportMode::PcodeGraphviz => ".gv",
            ScriptExportMode::Pcode | ScriptExportMode::PcodeHex => ".pcode",
            ScriptExportMode::Hex => ".hex",
            ScriptExportMode::Constants => ".txt",
        }
    }
}

impl Default for ScriptExportSettings {
    /// Java field defaults (`includeAllClasses = true`; the Java
    /// constructor takes `mode` first, so `Default` uses `AS`).
    fn default() -> Self {
        Self {
            mode: ScriptExportMode::As,
            flags: ScriptExportFlags::INCLUDE_ALL_CLASSES,
            assets_dir: None,
            threads: 0,
            deobfuscation_level: None,
        }
    }
}

// Documented deferrals (Java fields needing the script-export
// sibling seam): `singleFileWriter: FileTextWriter`,
// `ignoredInstanceMethods: Set<MethodBody>`,
// `ignoredInstanceTraits: Set<Trait>`,
// `restoredStatementFilter: BiConsumer<MethodBody, List<GraphTargetItem>>`
// are not modeled; the graph/method types live with the AS lanes.

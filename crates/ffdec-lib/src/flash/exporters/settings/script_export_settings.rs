// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ScriptExportSettings.java`
//! (`flash/exporters/settings/ScriptExportSettings.java`).

use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use crate::flash::exporters::modes::script_export_mode::ScriptExportMode;

/// Boolean export-option bits for
/// [`ScriptExportSettings::new`].
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct ScriptExportFlags(u8);

impl ScriptExportFlags {
    pub const SINGLE_FILE: Self = Self(1 << 0);
    pub const IGNORE_FRAME_SCRIPTS: Self = Self(1 << 1);
    pub const IGNORE_ACCESSIBILITY: Self = Self(1 << 2);
    pub const EXPORT_EMBED: Self = Self(1 << 3);
    pub const EXPORT_EMBED_FLA_MODE: Self = Self(1 << 4);
    pub const RESAMPLE_WAV: Self = Self(1 << 5);
    pub const INCLUDE_ALL_CLASSES: Self = Self(1 << 6);

    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for ScriptExportFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags, each accessed separately; packing into bits would only add accessors"
)]
/// Export settings (Java `ScriptExportSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptExportSettings {
    /// (Java `mode`).
    pub mode: ScriptExportMode,
    /// (Java `singleFile`).
    pub single_file: bool,
    /// (Java `ignoreFrameScripts`).
    pub ignore_frame_scripts: bool,
    /// (Java `ignoreAccessibility`).
    pub ignore_accessibility: bool,
    /// (Java `exportEmbed`).
    pub export_embed: bool,
    /// (Java `exportEmbedFlaMode`).
    pub export_embed_fla_mode: bool,
    /// (Java `resampleWav`).
    pub resample_wav: bool,
    /// (Java `assetsDir`).
    pub assets_dir: Option<String>,
    /// (Java `includeAllClasses`).
    pub include_all_classes: bool,
    /// Pack-render thread count (port plumbing;
    /// Java shares the application thread pool).
    /// `0` selects auto (available parallelism
    /// all available cores in the exporter).
    pub threads: usize,
    /// Heuristic local variable naming
    /// (port extension; default false).
    pub heuristic_local_names: bool,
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
            single_file: flags.contains(ScriptExportFlags::SINGLE_FILE),
            ignore_frame_scripts: flags.contains(ScriptExportFlags::IGNORE_FRAME_SCRIPTS),
            ignore_accessibility: flags.contains(ScriptExportFlags::IGNORE_ACCESSIBILITY),
            export_embed: flags.contains(ScriptExportFlags::EXPORT_EMBED),
            export_embed_fla_mode: flags.contains(ScriptExportFlags::EXPORT_EMBED_FLA_MODE),
            resample_wav: flags.contains(ScriptExportFlags::RESAMPLE_WAV),
            assets_dir,
            include_all_classes: flags.contains(ScriptExportFlags::INCLUDE_ALL_CLASSES),
            threads: 0,
            heuristic_local_names: false,
            deobfuscation_level: None,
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
            single_file: false,
            ignore_frame_scripts: false,
            ignore_accessibility: false,
            export_embed: false,
            export_embed_fla_mode: false,
            resample_wav: false,
            assets_dir: None,
            include_all_classes: true,
            threads: 0,
            heuristic_local_names: false,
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

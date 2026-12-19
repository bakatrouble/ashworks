// SPDX-License-Identifier: LGPL-3.0-or-later

//! Port of `ScriptExportSettings.java`
//! (`flash/exporters/settings/ScriptExportSettings.java`).

use crate::flash::abc::avm2::deobfuscation::DeobfuscationLevel;
use crate::flash::exporters::modes::script_export_mode::ScriptExportMode;

#[expect(
    clippy::struct_excessive_bools,
    reason = "Java fields are individual booleans"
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
    /// (FLEX-251 port extension; default false).
    pub heuristic_local_names: bool,
    /// Deobfuscation level (FLEX-256 port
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

    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "Java constructor mirrors the field list"
    )]
    /// New settings (Java constructor).
    #[must_use]
    pub fn new(
        mode: ScriptExportMode,
        single_file: bool,
        ignore_frame_scripts: bool,
        ignore_accessibility: bool,
        export_embed: bool,
        export_embed_fla_mode: bool,
        resample_wav: bool,
        assets_dir: Option<String>,
        include_all_classes: bool,
    ) -> Self {
        Self {
            mode,
            single_file,
            ignore_frame_scripts,
            ignore_accessibility,
            export_embed,
            export_embed_fla_mode,
            resample_wav,
            assets_dir,
            include_all_classes,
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

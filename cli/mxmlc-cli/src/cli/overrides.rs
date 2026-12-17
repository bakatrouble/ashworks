//! `MxmlcArgs::cli_overrides`: the covered-subset CLI layer for
//! `flex-config` resolution, built from the derive groups'
//! resolved accessors (short spellings win, as before).

use super::config_args::mxmlc_args::MxmlcArgs;
use flex_config::{CliOverrides, LocaleOccurrence};

impl MxmlcArgs {
    /// Build the CLI layer. `scanned_locale` is the raw-argv locale
    /// occurrence scan (`flex_config::normalize::scan_locale_occurrences`,
    /// computed by the driver from the pre-normalize argv): when it
    /// found occurrences it is authoritative (argv interleave of the
    /// two spellings and `+=` append flags survive only there);
    /// otherwise the parsed-field fallback applies.
    pub(crate) fn cli_overrides(
        &self,
        scanned_locale: Option<&[LocaleOccurrence]>,
    ) -> CliOverrides {
        let locale = match scanned_locale {
            Some(occurrences) if !occurrences.is_empty() => Some(occurrences.to_vec()),
            _ => self.paths.locale_occurrences(),
        };
        CliOverrides {
            target_player: self.target_player.target_player.clone(),
            swf_version: self.output_extras.swf_version.clone(),
            output: self.output.output.clone(),
            debug: self.compiler.debug_value(),
            advanced_telemetry: self.compiler.compiler_advanced_telemetry,
            mobile: self.compiler.compiler_mobile,
            optimize: self.compiler.optimize_value(),
            strict: self.compiler.strict_value(),
            allow_source_path_overlap: self.compiler.allow_source_path_overlap_value(),
            as3: self.compiler.as3,
            es: self.compiler.es,
            accessible: self.compiler.accessible_value(),
            keep_generated_actionscript: self.compiler.keep_generated_value(),
            locale,
            library_path: None,
            keep_as3_metadata: self.compiler.keep_as3_metadata_values(),
            warnings: self.compiler.warnings,
            show_actionscript_warnings: self.compiler.show_actionscript_value(),
            show_binding_warnings: self.compiler.show_binding_value(),
            show_deprecation_warnings: self.compiler.show_deprecation_value(),
            omit_trace_statements: self.compiler.omit_trace_value(),
            benchmark: self.swc_rsl.benchmark,
            benchmark_compiler_details: self
                .swc_rsl
                .benchmark_compiler_details
                .as_deref()
                .and_then(|v| v.trim().parse::<i64>().ok()),
        }
    }
}

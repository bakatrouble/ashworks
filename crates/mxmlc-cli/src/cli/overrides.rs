//! `MxmlcArgs::cli_overrides`: the covered-subset CLI layer for
//! `flex-config` resolution, built from the derive groups'
//! resolved accessors (short spellings win, as before).

use super::config_args::mxmlc_args::MxmlcArgs;
use flex_config::CliOverrides;

impl MxmlcArgs {
    pub(crate) fn cli_overrides(&self) -> CliOverrides {
        CliOverrides {
            target_player: self.target_player.target_player.clone(),
            swf_version: self.output_extras.swf_version.clone(),
            output: self.output.output.clone(),
            debug: self.compiler.debug_value(),
            advanced_telemetry: self.compiler.compiler_advanced_telemetry,
            optimize: self.compiler.optimize_value(),
            strict: self.compiler.strict_value(),
            as3: self.compiler.as3,
            es: self.compiler.es,
            accessible: self.compiler.accessible_value(),
            keep_generated_actionscript: self.compiler.keep_generated_value(),
            // `-locale` and `-compiler.locale` name the same
            // `compiler.locale` variable in the reference (short wins
            // here, matching the other bool aliases in this table).
            locale: self.paths.locale_values(),
            library_path: None,
            keep_as3_metadata: self.compiler.keep_as3_metadata_values(),
            warnings: self.compiler.warnings,
            show_actionscript_warnings: self.compiler.show_actionscript_value(),
            show_binding_warnings: self.compiler.show_binding_value(),
            show_deprecation_warnings: self.compiler.show_deprecation_value(),
            omit_trace_statements: self.compiler.omit_trace_value(),
        }
    }
}

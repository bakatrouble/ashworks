//! `Args::cli_overrides` (kept out of `args.rs` for the layout cap).

use super::args::{Args, split_multi};
use flex_config::CliOverrides;

impl Args {
    pub(crate) fn cli_overrides(&self) -> CliOverrides {
        CliOverrides {
            target_player: self.target_player.clone(),
            swf_version: self.swf_version.clone(),
            output: self.output.clone(),
            debug: self.debug.or(self.swc.dotted.compiler_debug),
            advanced_telemetry: self.swc.dotted.compiler_advanced_telemetry,
            optimize: self.optimize.or(self.swc.dotted.compiler_optimize),
            strict: self.strict.or(self.swc.dotted.compiler_strict),
            as3: self.swc.dotted.as3,
            es: self.swc.dotted.es,
            accessible: self.accessible.or(self.swc.dotted.compiler_accessible),
            keep_generated_actionscript: self
                .swc
                .keep_generated_actionscript
                .or(self.swc.dotted.keep_alias)
                .or(self.swc.dotted.compiler_keep_generated_actionscript),
            // `-locale` and `-compiler.locale` name the same
            // `compiler.locale` variable in the reference (short wins
            // here, matching the other bool aliases in this table).
            locale: split_multi(&self.locale)
                .or_else(|| split_multi(&self.swc.dotted.compiler_locale)),
            library_path: None,
            keep_as3_metadata: split_multi(&self.swc.compiler_keep_as3_metadata),
            warnings: self.swc.dotted.warnings,
            show_actionscript_warnings: self
                .swc
                .show_actionscript_warnings
                .or(self.swc.compiler_show_actionscript_warnings),
            show_binding_warnings: self
                .swc
                .show_binding_warnings
                .or(self.swc.compiler_show_binding_warnings),
            show_deprecation_warnings: self
                .swc
                .dotted
                .show_deprecation_warnings
                .or(self.swc.dotted.compiler_show_deprecation_warnings),
        }
    }
}

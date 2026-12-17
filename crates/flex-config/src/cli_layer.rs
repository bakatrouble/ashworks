//! CLI override layer (`CommandLineConfigurator` second pass): the
//! covered-subset [`CliOverrides`] plus [`FlexConfig::apply_cli`].

use super::{FlexConfig, LocaleOccurrence, Source, Tracked, fold_locale_layer};

/// CLI overrides for the covered subset. `None` = flag absent = keep lower
/// layer, mirroring the CLI-on-top re-parse in `Mxmlc.processConfiguration`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOverrides {
    pub target_player: Option<String>,
    pub swf_version: Option<String>,
    pub output: Option<String>,
    pub debug: Option<bool>,
    pub advanced_telemetry: Option<bool>,
    pub mobile: Option<bool>,
    pub optimize: Option<bool>,
    pub strict: Option<bool>,
    pub allow_source_path_overlap: Option<bool>,
    pub as3: Option<bool>,
    pub es: Option<bool>,
    pub accessible: Option<bool>,
    /// `compiler.locale` occurrences for this layer (Java append
    /// flags and per-occurrence grouping preserved); folded over the
    /// file layers by [`fold_locale_layer`] when applied.
    pub locale: Option<Vec<LocaleOccurrence>>,
    pub library_path: Option<Vec<String>>,
    pub keep_generated_actionscript: Option<bool>,
    pub keep_as3_metadata: Option<Vec<String>>,
    pub warnings: Option<bool>,
    pub show_actionscript_warnings: Option<bool>,
    pub show_binding_warnings: Option<bool>,
    pub show_deprecation_warnings: Option<bool>,
    pub omit_trace_statements: Option<bool>,
    /// `-benchmark` (top-level `Configuration` var, both tools).
    pub benchmark: Option<bool>,
    /// `-benchmark-compiler-details` raw Java int (top-level var).
    pub benchmark_compiler_details: Option<i64>,
}

/// One CLI bool flag (absent = keep lower layer).
fn apply_cli_bool(slot: &mut Tracked<bool>, value: Option<bool>) {
    if let Some(v) = value {
        *slot = Tracked::new(v, Source::Cli);
    }
}

impl FlexConfig {
    /// Layer CLI flags on top (`CommandLineConfigurator` second pass).
    /// Path lists from the CLI are used verbatim (Java resolves them
    /// against the working directory; no token expansion on this pass).
    pub fn apply_cli(&mut self, cli: &CliOverrides) {
        if let Some(v) = &cli.target_player {
            self.target_player = Tracked::new(v.clone(), Source::Cli);
        }
        if let Some(v) = &cli.swf_version {
            self.swf_version = Tracked::new(v.clone(), Source::Cli);
        }
        if let Some(v) = &cli.output {
            self.output = Some(Tracked::new(v.clone(), Source::Cli));
        }
        apply_cli_bool(&mut self.benchmark, cli.benchmark);
        if let Some(v) = cli.benchmark_compiler_details {
            self.benchmark_compiler_details = Tracked::new(v, Source::Cli);
        }
        let c = &mut self.compiler;
        apply_cli_bool(&mut c.debug, cli.debug);
        apply_cli_bool(&mut c.advanced_telemetry, cli.advanced_telemetry);
        apply_cli_bool(&mut c.mobile, cli.mobile);
        apply_cli_bool(&mut c.optimize, cli.optimize);
        apply_cli_bool(&mut c.strict, cli.strict);
        apply_cli_bool(
            &mut c.allow_source_path_overlap,
            cli.allow_source_path_overlap,
        );
        apply_cli_bool(&mut c.as3, cli.as3);
        apply_cli_bool(&mut c.es, cli.es);
        apply_cli_bool(&mut c.accessible, cli.accessible);
        apply_cli_bool(
            &mut c.keep_generated_actionscript,
            cli.keep_generated_actionscript,
        );
        if let Some(names) = &cli.keep_as3_metadata {
            // `CompilerConfiguration.cfgKeepAs3Metadata`: union onto
            // whatever earlier layers set.
            let mut merged = c.keep_as3_metadata.value.clone();
            for name in names {
                if !merged.contains(name) {
                    merged.push(name.clone());
                }
            }
            c.keep_as3_metadata = Tracked::new(merged, Source::Cli);
        }
        apply_cli_bool(&mut c.warnings, cli.warnings);
        apply_cli_bool(
            &mut c.show_actionscript_warnings,
            cli.show_actionscript_warnings,
        );
        apply_cli_bool(&mut c.show_binding_warnings, cli.show_binding_warnings);
        apply_cli_bool(
            &mut c.show_deprecation_warnings,
            cli.show_deprecation_warnings,
        );
        apply_cli_bool(&mut c.omit_trace_statements, cli.omit_trace_statements);
        if let Some(occurrences) = &cli.locale {
            let merged = fold_locale_layer(&c.locale.value, occurrences);
            c.locale = Tracked::new(merged, Source::Cli);
        }
        if let Some(v) = &cli.library_path {
            c.library_path = Tracked::new(v.clone(), Source::Cli);
        }
    }
}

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
    // Slice-2 (FLEX-316): the 60 compiler-affecting gap options.
    // `None` = flag absent = keep lower layer, as above; lists are
    // the derive groups' occurrence strings.
    pub compress: Option<bool>,
    pub doc: Option<bool>,
    pub enable_runtime_design_layers: Option<bool>,
    pub isolate_styles: Option<bool>,
    pub keep_all_type_selectors: Option<bool>,
    pub keep_generated_signatures: Option<bool>,
    pub report_invalid_styles_as_warnings: Option<bool>,
    pub show_invalid_css_property_warnings: Option<bool>,
    pub resource_hack: Option<bool>,
    pub incremental: Option<bool>,
    pub fonts_flash_type: Option<bool>,
    pub mxml_qualified_type_selectors: Option<bool>,
    pub context_root: Option<String>,
    pub actionscript_file_encoding: Option<String>,
    pub minimum_supported_version: Option<String>,
    pub mxml_compatibility_version: Option<String>,
    pub mxml_minimum_supported_version: Option<String>,
    pub signature_directory: Option<String>,
    pub preloader: Option<String>,
    pub fonts_language_range: Option<String>,
    pub define: Option<Vec<String>>,
    pub source_path: Option<Vec<String>>,
    pub theme: Option<Vec<String>>,
    pub namespaces_namespace: Option<Vec<String>>,
    pub services: Option<Vec<String>>,
    pub external_library_path: Option<Vec<String>>,
    pub include_libraries: Option<Vec<String>>,
    pub defaults_css_files: Option<Vec<String>>,
    pub fonts_local_font_paths: Option<Vec<String>>,
    pub use_network: Option<bool>,
    pub default_size: Option<Vec<String>>,
    pub default_background_color: Option<String>,
    pub default_frame_rate: Option<String>,
    pub default_script_limits: Option<Vec<String>>,
    pub externs: Option<Vec<String>>,
    pub includes: Option<Vec<String>>,
    pub include_inheritance_dependencies_only: Option<bool>,
    pub include_resource_bundles: Option<Vec<String>>,
    pub resource_bundle_list: Option<String>,
    pub runtime_shared_libraries: Option<Vec<String>>,
    pub runtime_shared_library_path: Option<Vec<String>>,
    pub rsl_application_domain: Option<Vec<String>>,
    pub static_link_runtime_shared_libraries: Option<bool>,
    pub frames_frame: Option<Vec<String>>,
    pub metadata_title: Option<String>,
    pub metadata_creator: Option<String>,
    pub metadata_publisher: Option<String>,
    pub metadata_date: Option<String>,
    pub metadata_description: Option<String>,
    pub metadata_language: Option<Vec<String>>,
    pub metadata_contributor: Option<Vec<String>>,
    pub metadata_localized_title: Option<Vec<String>>,
    pub metadata_localized_description: Option<Vec<String>>,
    pub optimizer_optimize: Option<bool>,
    pub optimizer_passes: Option<Vec<String>>,
    pub tools_locale: Option<String>,
    pub projector: Option<String>,
    pub generate_frame_loader: Option<bool>,
    pub licenses_license: Option<Vec<String>>,
    pub raw_metadata: Option<String>,
}

/// One CLI bool flag (absent = keep lower layer).
fn apply_cli_bool(slot: &mut Tracked<bool>, value: Option<bool>) {
    if let Some(v) = value {
        *slot = Tracked::new(v, Source::Cli);
    }
}

fn apply_cli_string(slot: &mut Option<Tracked<String>>, value: Option<&str>) {
    if let Some(v) = value {
        *slot = Some(Tracked::new(v.to_string(), Source::Cli));
    }
}

fn apply_cli_pair(slot: &mut Option<Tracked<Vec<String>>>, value: Option<&Vec<String>>) {
    if let Some(v) = value {
        *slot = Some(Tracked::new(v.clone(), Source::Cli));
    }
}

fn apply_cli_list(slot: &mut Tracked<Vec<String>>, value: Option<&Vec<String>>) {
    if let Some(v) = value {
        *slot = Tracked::new(v.clone(), Source::Cli);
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
        self.apply_cli_sections(cli);
    }

    /// Slice-2 (FLEX-316) CLI arms, split from `apply_cli`
    /// for the line cap.
    fn apply_cli_sections(&mut self, cli: &CliOverrides) {
        let c = &mut self.compiler;
        // Slice-2 compiler additions.
        apply_cli_bool(&mut c.compress, cli.compress);
        apply_cli_bool(&mut c.doc, cli.doc);
        apply_cli_bool(
            &mut c.enable_runtime_design_layers,
            cli.enable_runtime_design_layers,
        );
        apply_cli_bool(&mut c.isolate_styles, cli.isolate_styles);
        apply_cli_bool(&mut c.keep_all_type_selectors, cli.keep_all_type_selectors);
        apply_cli_bool(
            &mut c.keep_generated_signatures,
            cli.keep_generated_signatures,
        );
        apply_cli_bool(
            &mut c.report_invalid_styles_as_warnings,
            cli.report_invalid_styles_as_warnings,
        );
        apply_cli_bool(
            &mut c.show_invalid_css_property_warnings,
            cli.show_invalid_css_property_warnings,
        );
        apply_cli_bool(&mut c.resource_hack, cli.resource_hack);
        apply_cli_bool(&mut c.incremental, cli.incremental);
        apply_cli_bool(&mut c.fonts_flash_type, cli.fonts_flash_type);
        apply_cli_bool(
            &mut c.mxml_qualified_type_selectors,
            cli.mxml_qualified_type_selectors,
        );
        apply_cli_string(&mut c.context_root, cli.context_root.as_deref());
        apply_cli_string(
            &mut c.actionscript_file_encoding,
            cli.actionscript_file_encoding.as_deref(),
        );
        apply_cli_string(
            &mut c.minimum_supported_version,
            cli.minimum_supported_version.as_deref(),
        );
        apply_cli_string(
            &mut c.mxml_compatibility_version,
            cli.mxml_compatibility_version.as_deref(),
        );
        apply_cli_string(
            &mut c.mxml_minimum_supported_version,
            cli.mxml_minimum_supported_version.as_deref(),
        );
        apply_cli_string(
            &mut c.signature_directory,
            cli.signature_directory.as_deref(),
        );
        apply_cli_string(&mut c.preloader, cli.preloader.as_deref());
        apply_cli_string(
            &mut c.fonts_language_range,
            cli.fonts_language_range.as_deref(),
        );
        apply_cli_list(&mut c.define, cli.define.as_ref());
        apply_cli_list(&mut c.source_path, cli.source_path.as_ref());
        apply_cli_list(&mut c.theme, cli.theme.as_ref());
        apply_cli_list(
            &mut c.namespaces_namespace,
            cli.namespaces_namespace.as_ref(),
        );
        apply_cli_list(&mut c.services, cli.services.as_ref());
        apply_cli_list(
            &mut c.external_library_path,
            cli.external_library_path.as_ref(),
        );
        apply_cli_list(&mut c.include_libraries, cli.include_libraries.as_ref());
        apply_cli_list(&mut c.defaults_css_files, cli.defaults_css_files.as_ref());
        apply_cli_list(
            &mut c.fonts_local_font_paths,
            cli.fonts_local_font_paths.as_ref(),
        );
        self.apply_cli_top_sections(cli);
    }

    /// Slice-2 top-level sections CLI arms.
    fn apply_cli_top_sections(&mut self, cli: &CliOverrides) {
        let movie = &mut self.movie_defaults;
        apply_cli_bool(&mut movie.use_network, cli.use_network);
        apply_cli_pair(&mut movie.default_size, cli.default_size.as_ref());
        apply_cli_string(
            &mut movie.default_background_color,
            cli.default_background_color.as_deref(),
        );
        apply_cli_string(
            &mut movie.default_frame_rate,
            cli.default_frame_rate.as_deref(),
        );
        apply_cli_pair(
            &mut movie.default_script_limits,
            cli.default_script_limits.as_ref(),
        );
        let swc = &mut self.swc_rsl;
        apply_cli_list(&mut swc.externs, cli.externs.as_ref());
        apply_cli_list(&mut swc.includes, cli.includes.as_ref());
        apply_cli_bool(
            &mut swc.include_inheritance_dependencies_only,
            cli.include_inheritance_dependencies_only,
        );
        apply_cli_list(
            &mut swc.include_resource_bundles,
            cli.include_resource_bundles.as_ref(),
        );
        apply_cli_string(
            &mut swc.resource_bundle_list,
            cli.resource_bundle_list.as_deref(),
        );
        apply_cli_list(
            &mut swc.runtime_shared_libraries,
            cli.runtime_shared_libraries.as_ref(),
        );
        apply_cli_list(
            &mut swc.runtime_shared_library_path,
            cli.runtime_shared_library_path.as_ref(),
        );
        apply_cli_list(
            &mut swc.rsl_application_domain,
            cli.rsl_application_domain.as_ref(),
        );
        apply_cli_bool(
            &mut swc.static_link_runtime_shared_libraries,
            cli.static_link_runtime_shared_libraries,
        );
        apply_cli_list(&mut swc.frames_frame, cli.frames_frame.as_ref());
        let m = &mut self.metadata;
        apply_cli_string(&mut m.title, cli.metadata_title.as_deref());
        apply_cli_string(&mut m.creator, cli.metadata_creator.as_deref());
        apply_cli_string(&mut m.publisher, cli.metadata_publisher.as_deref());
        apply_cli_string(&mut m.date, cli.metadata_date.as_deref());
        apply_cli_string(&mut m.description, cli.metadata_description.as_deref());
        apply_cli_list(&mut m.language, cli.metadata_language.as_ref());
        apply_cli_list(&mut m.contributor, cli.metadata_contributor.as_ref());
        apply_cli_list(
            &mut m.localized_title,
            cli.metadata_localized_title.as_ref(),
        );
        apply_cli_list(
            &mut m.localized_description,
            cli.metadata_localized_description.as_ref(),
        );
        apply_cli_bool(&mut self.optimizer.optimize, cli.optimizer_optimize);
        apply_cli_list(&mut self.optimizer.passes, cli.optimizer_passes.as_ref());
        apply_cli_string(&mut self.tools_locale, cli.tools_locale.as_deref());
        apply_cli_string(&mut self.projector, cli.projector.as_deref());
        apply_cli_string(&mut self.raw_metadata, cli.raw_metadata.as_deref());
        apply_cli_bool(&mut self.generate_frame_loader, cli.generate_frame_loader);
        apply_cli_list(&mut self.licenses_license, cli.licenses_license.as_ref());
    }
}

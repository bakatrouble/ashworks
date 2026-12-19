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
        let mut out = CliOverrides {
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
            ..Default::default()
        };
        self.fill_slice2_overrides(&mut out);
        out
    }

    /// Slice-2 (FLEX-316) group->`CliOverrides` mapping, split
    /// from `cli_overrides` for the line cap.
    fn fill_slice2_overrides(&self, out: &mut CliOverrides) {
        out.compress = self.compiler.compiler_compress;
        out.doc = self.compiler.compiler_doc;
        out.enable_runtime_design_layers = self.compiler.compiler_enable_runtime_design_layers;
        out.isolate_styles = self.compiler.compiler_isolate_styles;
        out.keep_all_type_selectors = self.compiler.compiler_keep_all_type_selectors;
        out.keep_generated_signatures = self.compiler.compiler_keep_generated_signatures;
        out.report_invalid_styles_as_warnings =
            self.compiler.compiler_report_invalid_styles_as_warnings;
        out.show_invalid_css_property_warnings =
            self.compiler.compiler_show_invalid_css_property_warnings;
        out.resource_hack = self.compiler.compiler_resource_hack;
        out.incremental = self.compiler.compiler_incremental;
        out.fonts_flash_type = self.compiler.compiler_fonts_flash_type;
        out.mxml_qualified_type_selectors = self.compiler.compiler_mxml_qualified_type_selectors;
        out.context_root
            .clone_from(&self.dotted.compiler_context_root);
        out.actionscript_file_encoding
            .clone_from(&self.dotted.compiler_actionscript_file_encoding);
        out.minimum_supported_version
            .clone_from(&self.dotted.compiler_minimum_supported_version);
        out.mxml_compatibility_version
            .clone_from(&self.compiler.compiler_mxml_compatibility_version);
        out.mxml_minimum_supported_version
            .clone_from(&self.dotted.compiler_mxml_minimum_supported_version);
        out.signature_directory
            .clone_from(&self.dotted.compiler_signature_directory);
        out.preloader.clone_from(&self.dotted.compiler_preloader);
        out.fonts_language_range
            .clone_from(&self.dotted.compiler_fonts_language_range);
        out.define = list_or_none(&self.compiler.define_values());
        out.source_path = list_or_none(&self.paths.source_path);
        out.theme = list_or_none(&self.paths.theme);
        out.namespaces_namespace = list_or_none(&self.paths.namespace);
        out.services = list_or_none(&self.paths.compiler_services);
        out.external_library_path = list_or_none(&self.paths.compiler_external_library_path);
        out.include_libraries = list_or_none(&self.swc_rsl.compiler_include_libraries);
        out.defaults_css_files = list_or_none(&self.dotted.compiler_defaults_css_files);
        out.fonts_local_font_paths = list_or_none(&self.dotted.compiler_fonts_local_font_paths);
        out.use_network = self.defaults.use_network;
        out.default_size.clone_from(&self.defaults.default_size);
        out.default_background_color
            .clone_from(&self.defaults.default_background_color);
        out.default_frame_rate
            .clone_from(&self.defaults.default_frame_rate);
        out.default_script_limits
            .clone_from(&self.defaults.default_script_limits);
        out.externs = list_or_none(&self.swc_rsl.externs);
        out.includes = list_or_none(&self.swc_rsl.includes);
        out.include_inheritance_dependencies_only =
            self.swc_rsl.include_inheritance_dependencies_only;
        out.include_resource_bundles = list_or_none(&self.swc_rsl.include_resource_bundles);
        out.resource_bundle_list
            .clone_from(&self.swc_rsl.resource_bundle_list);
        out.runtime_shared_libraries = list_or_none(&self.swc_rsl.runtime_shared_libraries);
        out.runtime_shared_library_path = list_or_none(&self.swc_rsl.runtime_shared_library_path);
        out.rsl_application_domain = list_or_none(&self.swc_rsl.rsl_domain);
        out.static_link_runtime_shared_libraries = self.swc_rsl.static_link_rsl;
        out.frames_frame = list_or_none(&self.swc_rsl.frames_frame);
        out.metadata_title.clone_from(&self.dotted.metadata_title);
        out.metadata_creator
            .clone_from(&self.dotted.metadata_creator);
        out.metadata_publisher
            .clone_from(&self.dotted.metadata_publisher);
        out.metadata_date.clone_from(&self.dotted.metadata_date);
        out.metadata_description
            .clone_from(&self.dotted.metadata_description);
        out.metadata_language = list_or_none(&self.dotted.metadata_language);
        out.metadata_contributor = list_or_none(&self.dotted.metadata_contributor);
        out.metadata_localized_title = list_or_none(&self.dotted.metadata_localized_title);
        out.metadata_localized_description =
            list_or_none(&self.dotted.metadata_localized_description);
        out.optimizer_optimize = self.optimizer.optimizer_optimize;
        out.optimizer_passes = list_or_none(&self.optimizer.optimizer_passes);
        out.tools_locale.clone_from(&self.dotted.tools_locale);
        out.projector.clone_from(&self.dotted.projector);
        out.generate_frame_loader = self.compiler.generate_frame_loader;
        out.licenses_license = list_or_none(&self.dotted.licenses_license);
        out.raw_metadata.clone_from(&self.dotted.raw_metadata);
    }
}

/// `Some` only when the group list was given (empty = absent).
fn list_or_none(values: &[String]) -> Option<Vec<String>> {
    (!values.is_empty()).then(|| values.to_vec())
}

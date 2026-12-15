//! Exhaustive old-`Args` -> unified mapping for the equivalence
//! guardrail. Every field is copied; adding a field to either side
//! without mapping it here fails to compile or fails `assert_equiv`
//! on the defaults case.

use flex_config_cli::mxmlc_args::MxmlcArgs;
use mxmlc_cli::cli::args::Args;

/// Map a parsed current `mxmlc-cli` `Args` into the unified struct,
/// field for field (group homes differ; values must not).
#[allow(
    clippy::assigning_clones,
    clippy::too_many_lines,
    reason = "exhaustive field-copy mapping in the equivalence oracle"
)]
pub fn from_old(old: &Args) -> MxmlcArgs {
    let mut out = MxmlcArgs::default();
    out.invocation.version = old.version;
    out.invocation.help = old.help.clone();
    out.invocation.load_config = old.load_config.clone();
    out.invocation.load_config_append = old.load_config_append;
    out.invocation.project = old.project.clone();
    out.invocation.flexlib = old.flexlib.clone();
    out.invocation.configname = old.configname.clone();

    out.output.output = old.output.clone();
    out.output.target_player = old.target_player.clone();
    out.output.swf_version = old.swf_version.clone();
    out.output.dump_config = old.dump_config.clone();
    out.output.link_report = old.link_report.clone();
    out.output.target = old.target.clone();

    out.diagnostics.check = old.check;
    out.diagnostics.diagnostics_format = old.diagnostics_format.clone();
    out.diagnostics.diagnostics_output = old.diagnostics_output.clone();

    out.paths.source_path = old.source_path.clone();
    out.paths.locale = old.locale.clone();
    out.paths.theme = old.theme.clone();
    out.paths.namespace = old.namespace.clone();
    out.paths.compiler_library_path = old.swc.compiler_library_path.clone();
    out.paths.l_alias = old.swc.dotted.l_alias.clone();
    out.paths.compiler_external_library_path = old.swc.compiler_external_library_path.clone();
    out.paths.compiler_source_path = old.swc.compiler_source_path.clone();
    out.paths.compiler_services = old.swc.compiler_services.clone();
    out.paths.compiler_namespaces_namespace = old.swc.compiler_namespaces_namespace.clone();
    out.paths.compiler_locale = old.swc.dotted.compiler_locale.clone();

    out.compiler.debug = old.debug;
    out.compiler.optimize = old.optimize;
    out.compiler.strict = old.strict;
    out.compiler.accessible = old.accessible;
    out.compiler.compiler_debug = old.swc.dotted.compiler_debug;
    out.compiler.compiler_optimize = old.swc.dotted.compiler_optimize;
    out.compiler.compiler_strict = old.swc.dotted.compiler_strict;
    out.compiler.compiler_accessible = old.swc.dotted.compiler_accessible;
    out.compiler.compiler_advanced_telemetry = old.swc.dotted.compiler_advanced_telemetry;
    out.compiler.compiler_compress = old.swc.dotted.compiler_compress;
    out.compiler.compiler_enable_runtime_design_layers =
        old.swc.dotted.compiler_enable_runtime_design_layers;
    out.compiler.compiler_isolate_styles = old.swc.dotted.compiler_isolate_styles;
    out.compiler.compiler_keep_all_type_selectors = old.swc.dotted.compiler_keep_all_type_selectors;
    out.compiler.compiler_report_invalid_styles_as_warnings =
        old.swc.dotted.compiler_report_invalid_styles_as_warnings;
    out.compiler.compiler_show_invalid_css_property_warnings =
        old.swc.dotted.compiler_show_invalid_css_property_warnings;
    out.compiler.generate_frame_loader = old.swc.dotted.generate_frame_loader;
    out.compiler.compiler_fonts_flash_type = old.swc.dotted.compiler_fonts_flash_type;
    out.compiler.compiler_mxml_qualified_type_selectors =
        old.swc.dotted.compiler_mxml_qualified_type_selectors;
    out.compiler.compiler_keep_generated_signatures =
        old.swc.dotted.compiler_keep_generated_signatures;
    out.compiler.compiler_keep_generated_actionscript =
        old.swc.dotted.compiler_keep_generated_actionscript;
    out.compiler.as3 = old.swc.dotted.as3;
    out.compiler.es = old.swc.dotted.es;
    out.compiler.warnings = old.swc.dotted.warnings;
    out.compiler.compiler_mxml_compatibility_version =
        old.swc.compiler_mxml_compatibility_version.clone();
    out.compiler.compiler_mobile = old.swc.compiler_mobile;
    out.compiler.compiler_incremental = old.swc.dotted.compiler_incremental;
    out.compiler.compiler_doc = old.swc.dotted.compiler_doc;
    out.compiler.compiler_resource_hack = old.swc.dotted.compiler_resource_hack;
    out.compiler.keep_generated_actionscript = old.swc.keep_generated_actionscript;
    out.compiler.keep_alias = old.swc.dotted.keep_alias;
    out.compiler.show_actionscript_warnings = old.swc.show_actionscript_warnings;
    out.compiler.compiler_show_actionscript_warnings = old.swc.compiler_show_actionscript_warnings;
    out.compiler.show_binding_warnings = old.swc.show_binding_warnings;
    out.compiler.compiler_show_binding_warnings = old.swc.compiler_show_binding_warnings;
    out.compiler.compiler_show_deprecation_warnings =
        old.swc.dotted.compiler_show_deprecation_warnings;
    out.compiler.show_deprecation_warnings = old.swc.dotted.show_deprecation_warnings;
    out.compiler.compiler_keep_as3_metadata = old.swc.compiler_keep_as3_metadata.clone();
    out.compiler.compiler_define = old.swc.dotted.compiler_define.clone();
    out.compiler.define = old.swc.dotted.define.clone();

    out.defaults.use_network = old.use_network;
    out.defaults.default_size = old.default_size.clone();
    out.defaults.default_background_color = old.default_background_color.clone();
    out.defaults.default_script_limits = old.default_script_limits.clone();
    out.defaults.default_frame_rate = old.default_frame_rate.clone();

    out.swc_rsl.compiler_include_libraries = old.swc.compiler_include_libraries.clone();
    out.swc_rsl.externs = old.swc.externs.clone();
    out.swc_rsl.includes = old.swc.includes.clone();
    out.swc_rsl.include_inheritance_dependencies_only =
        old.swc.include_inheritance_dependencies_only;
    out.swc_rsl.include_resource_bundles = old.swc.include_resource_bundles.clone();
    out.swc_rsl.resource_bundle_list = old.swc.resource_bundle_list.clone();
    out.swc_rsl.benchmark = old.swc.benchmark;
    out.swc_rsl.runtime_shared_library_path = old.runtime_shared_library_path.clone();
    out.swc_rsl.runtime_shared_libraries = old.swc.runtime_shared_libraries.clone();
    out.swc_rsl.static_link_rsl = old.static_link_rsl;
    out.swc_rsl.frames_frame = old.frames_frame.clone();
    out.swc_rsl.rsl_domain = old.swc.dotted.rsl_domain.clone();

    out.dotted.compiler_context_root = old.swc.dotted.compiler_context_root.clone();
    out.dotted.compiler_fonts_local_font_paths =
        old.swc.dotted.compiler_fonts_local_font_paths.clone();
    out.dotted.compiler_fonts_language_range = old.swc.dotted.compiler_fonts_language_range.clone();
    out.dotted.compiler_actionscript_file_encoding =
        old.swc.dotted.compiler_actionscript_file_encoding.clone();
    out.dotted.compiler_minimum_supported_version =
        old.swc.dotted.compiler_minimum_supported_version.clone();
    out.dotted.compiler_mxml_minimum_supported_version = old
        .swc
        .dotted
        .compiler_mxml_minimum_supported_version
        .clone();
    out.dotted.compiler_signature_directory = old.swc.dotted.compiler_signature_directory.clone();
    out.dotted.compiler_preloader = old.swc.dotted.compiler_preloader.clone();
    out.dotted.compiler_defaults_css_files = old.swc.dotted.compiler_defaults_css_files.clone();
    out.dotted.tools_locale = old.swc.dotted.tools_locale.clone();
    out.dotted.projector = old.swc.dotted.projector.clone();
    out.dotted.metadata_title = old.swc.dotted.metadata_title.clone();
    out.dotted.metadata_creator = old.swc.dotted.metadata_creator.clone();
    out.dotted.metadata_publisher = old.swc.dotted.metadata_publisher.clone();
    out.dotted.metadata_language = old.swc.dotted.metadata_language.clone();
    out.dotted.metadata_date = old.swc.dotted.metadata_date.clone();
    out.dotted.metadata_description = old.swc.dotted.metadata_description.clone();
    out.dotted.metadata_contributor = old.swc.dotted.metadata_contributor.clone();
    out.dotted.metadata_localized_title = old.swc.dotted.metadata_localized_title.clone();
    out.dotted.metadata_localized_description =
        old.swc.dotted.metadata_localized_description.clone();
    out.dotted.raw_metadata = old.swc.dotted.raw_metadata.clone();
    out.dotted.licenses_license = old.swc.dotted.licenses_license.clone();

    out.optimizer.optimizer_optimize = old.optimizer.optimizer_optimize;
    out.optimizer.optimizer_passes = old.optimizer.optimizer_passes.clone();

    out.file_specs = old.file_specs.clone();
    out
}

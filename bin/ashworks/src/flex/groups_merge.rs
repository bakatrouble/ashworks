//! Layer-merge rules for project mode: CLI segment
//! groups layered over project-file groups — scalars replace
//! when the CLI set them, lists concatenate project-first
//! (the argv composition the project layer previously built
//! as strings; precedence).

use ash_compiler::compc::args::CompcInvocation;
use ash_compiler::mxmlc::cli::arg_defs::mxmlc_arg_defs::MxmlcArgs;

fn replace<T: Clone>(slot: &mut Option<T>, upper: Option<&T>) {
    if let Some(value) = upper {
        *slot = Some(value.clone());
    }
}

fn extend(slot: &mut Vec<String>, upper: &[String]) {
    slot.extend(upper.iter().cloned());
}

/// Layer CLI segment groups over project-file groups (project
/// mode precedence: scalars replace when the CLI set them, lists
/// concatenate project-first — the argv composition this layer
/// previously built as strings).
pub(crate) fn merge_cli_over(base: &mut MxmlcArgs, upper: &MxmlcArgs) {
    replace(&mut base.tokens.flexlib, upper.tokens.flexlib.as_ref());
    replace(
        &mut base.tokens.configname,
        upper.tokens.configname.as_ref(),
    );
    replace(
        &mut base.invocation.project,
        upper.invocation.project.as_ref(),
    );
    extend(
        &mut base.invocation.load_config,
        &upper.invocation.load_config,
    );
    replace(&mut base.output.output, upper.output.output.as_ref());
    replace(
        &mut base.target_player.target_player,
        upper.target_player.target_player.as_ref(),
    );
    replace(
        &mut base.output_extras.swf_version,
        upper.output_extras.swf_version.as_ref(),
    );
    replace(
        &mut base.output_extras.link_report,
        upper.output_extras.link_report.as_ref(),
    );
    replace(
        &mut base.output_extras.dump_config,
        upper.output_extras.dump_config.as_ref(),
    );
    extend(&mut base.output_extras.target, &upper.output_extras.target);
    replace(
        &mut base.diagnostics.diagnostics_format,
        upper.diagnostics.diagnostics_format.as_ref(),
    );
    replace(
        &mut base.diagnostics_extras.check,
        upper.diagnostics_extras.check.as_ref(),
    );
    replace(
        &mut base.diagnostics_extras.diagnostics_output,
        upper.diagnostics_extras.diagnostics_output.as_ref(),
    );
    replace(
        &mut base.diagnostics_extras.max_errors,
        upper.diagnostics_extras.max_errors.as_ref(),
    );
    extend(&mut base.paths.source_path, &upper.paths.source_path);
    extend(&mut base.paths.locale, &upper.paths.locale);
    extend(&mut base.paths.theme, &upper.paths.theme);
    extend(&mut base.paths.namespace, &upper.paths.namespace);
    extend(
        &mut base.paths.compiler_library_path,
        &upper.paths.compiler_library_path,
    );
    extend(
        &mut base.paths.compiler_external_library_path,
        &upper.paths.compiler_external_library_path,
    );
    extend(&mut base.paths.l_alias, &upper.paths.l_alias);
    extend(
        &mut base.paths.compiler_services,
        &upper.paths.compiler_services,
    );
    merge_compiler_and_default_groups(base, upper);
}

/// Compiler/defaults/SWC/dotted/optimizer tail of
/// `merge_cli_over` (split for the line cap).
fn merge_compiler_and_default_groups(base: &mut MxmlcArgs, upper: &MxmlcArgs) {
    let b = &mut base.compiler;
    let u = &upper.compiler;
    replace(&mut b.debug, u.debug.as_ref());
    replace(&mut b.optimize, u.optimize.as_ref());
    replace(&mut b.strict, u.strict.as_ref());
    replace(
        &mut b.allow_source_path_overlap,
        u.allow_source_path_overlap.as_ref(),
    );
    replace(&mut b.accessible, u.accessible.as_ref());
    replace(
        &mut b.compiler_advanced_telemetry,
        u.compiler_advanced_telemetry.as_ref(),
    );
    replace(&mut b.compiler_compress, u.compiler_compress.as_ref());
    replace(
        &mut b.generate_frame_loader,
        u.generate_frame_loader.as_ref(),
    );
    replace(&mut b.as3, u.as3.as_ref());
    replace(&mut b.es, u.es.as_ref());
    replace(&mut b.warnings, u.warnings.as_ref());
    replace(&mut b.compiler_mobile, u.compiler_mobile.as_ref());
    replace(
        &mut b.incremental_cache_dir,
        u.incremental_cache_dir.as_ref(),
    );
    replace(&mut b.jobs, u.jobs.as_ref());
    replace(
        &mut b.keep_generated_actionscript,
        u.keep_generated_actionscript.as_ref(),
    );
    replace(
        &mut b.show_actionscript_warnings,
        u.show_actionscript_warnings.as_ref(),
    );
    replace(
        &mut b.show_binding_warnings,
        u.show_binding_warnings.as_ref(),
    );
    replace(
        &mut b.show_deprecation_warnings,
        u.show_deprecation_warnings.as_ref(),
    );
    replace(
        &mut b.omit_trace_statements,
        u.omit_trace_statements.as_ref(),
    );
    extend(&mut b.define, &u.define);
    extend(
        &mut b.compiler_keep_as3_metadata,
        &u.compiler_keep_as3_metadata,
    );
    replace(&mut b.compiler_incremental, u.compiler_incremental.as_ref());
    replace(&mut b.compiler_doc, u.compiler_doc.as_ref());
    let b = &mut base.defaults;
    let u = &upper.defaults;
    replace(&mut b.use_network, u.use_network.as_ref());
    replace(&mut b.default_size, u.default_size.as_ref());
    replace(
        &mut b.default_background_color,
        u.default_background_color.as_ref(),
    );
    replace(
        &mut b.default_script_limits,
        u.default_script_limits.as_ref(),
    );
    replace(&mut b.default_frame_rate, u.default_frame_rate.as_ref());
    merge_swc_rsl_groups(base, upper);
}

/// SWC/RSL/dotted/optimizer tail of `merge_cli_tail`
/// (split for the line cap).
fn merge_swc_rsl_groups(base: &mut MxmlcArgs, upper: &MxmlcArgs) {
    let b = &mut base.swc_rsl;
    let u = &upper.swc_rsl;
    extend(
        &mut b.compiler_include_libraries,
        &u.compiler_include_libraries,
    );
    extend(&mut b.externs, &u.externs);
    extend(&mut b.includes, &u.includes);
    extend(&mut b.include_resource_bundles, &u.include_resource_bundles);
    extend(
        &mut b.runtime_shared_library_path,
        &u.runtime_shared_library_path,
    );
    extend(&mut b.runtime_shared_libraries, &u.runtime_shared_libraries);
    extend(&mut b.rsl_domain, &u.rsl_domain);
    extend(&mut b.frames_frame, &u.frames_frame);
    replace(
        &mut b.include_inheritance_dependencies_only,
        u.include_inheritance_dependencies_only.as_ref(),
    );
    replace(&mut b.resource_bundle_list, u.resource_bundle_list.as_ref());
    replace(&mut b.benchmark, u.benchmark.as_ref());
    replace(
        &mut b.benchmark_compiler_details,
        u.benchmark_compiler_details.as_ref(),
    );
    replace(&mut b.static_link_rsl, u.static_link_rsl.as_ref());
    let b = &mut base.dotted;
    let u = &upper.dotted;
    replace(&mut b.tools_locale, u.tools_locale.as_ref());
    replace(&mut b.projector, u.projector.as_ref());
    replace(&mut b.raw_metadata, u.raw_metadata.as_ref());
    extend(
        &mut b.compiler_defaults_css_files,
        &u.compiler_defaults_css_files,
    );
    extend(&mut b.licenses_license, &u.licenses_license);
    replace(
        &mut base.optimizer.optimizer_optimize,
        upper.optimizer.optimizer_optimize.as_ref(),
    );
    extend(
        &mut base.optimizer.optimizer_passes,
        &upper.optimizer.optimizer_passes,
    );
    if !upper.file_specs.is_empty() {
        base.file_specs.clone_from(&upper.file_specs);
    }
}

pub(crate) fn merge_lib_over(base: &mut CompcInvocation, upper: &CompcInvocation) {
    replace(&mut base.flexlib, upper.flexlib.as_ref());
    replace(&mut base.configname, upper.configname.as_ref());
    extend(&mut base.load_config, &upper.load_config);
    replace(&mut base.output, upper.output.as_ref());
    replace(&mut base.target_player, upper.target_player.as_ref());
    replace(&mut base.compute_digest, upper.compute_digest.as_ref());
    replace(&mut base.debug, upper.debug.as_ref());
    replace(
        &mut base.omit_trace_statements,
        upper.omit_trace_statements.as_ref(),
    );
    replace(
        &mut base.allow_source_path_overlap,
        upper.allow_source_path_overlap.as_ref(),
    );
    replace(&mut base.benchmark, upper.benchmark.as_ref());
    replace(
        &mut base.benchmark_compiler_details,
        upper.benchmark_compiler_details.as_ref(),
    );
    replace(&mut base.jobs, upper.jobs.as_ref());
    replace(
        &mut base.incremental_cache_dir,
        upper.incremental_cache_dir.as_ref(),
    );
    replace(&mut base.check, upper.check.as_ref());
    replace(&mut base.size_report, upper.size_report.as_ref());
    replace(&mut base.link_report, upper.link_report.as_ref());
    replace(
        &mut base.diagnostics_format,
        upper.diagnostics_format.as_ref(),
    );
    replace(
        &mut base.diagnostics_output,
        upper.diagnostics_output.as_ref(),
    );
    if upper.directory {
        base.directory = true;
    }
    extend(&mut base.source_path, &upper.source_path);
    extend(&mut base.library_path, &upper.library_path);
    extend(
        &mut base.external_library_path,
        &upper.external_library_path,
    );
    extend(&mut base.locale, &upper.locale);
    extend(&mut base.namespaces, &upper.namespaces);
    extend(&mut base.keep_as3_metadata, &upper.keep_as3_metadata);
    extend(&mut base.include_classes, &upper.include_classes);
    extend(&mut base.include_sources, &upper.include_sources);
    extend(&mut base.include_namespaces, &upper.include_namespaces);
    extend(
        &mut base.include_resource_bundles,
        &upper.include_resource_bundles,
    );
    extend(&mut base.include_files, &upper.include_files);
    extend(&mut base.include_libraries, &upper.include_libraries);
    if !upper.locale_scan.is_empty() {
        let mut scan = std::mem::take(&mut base.locale_scan);
        scan.extend(upper.locale_scan.iter().cloned());
        base.locale_scan = scan;
    }
}

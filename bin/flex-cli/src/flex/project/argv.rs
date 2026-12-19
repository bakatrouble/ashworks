//! Translating a resolved target into pipeline argv: every
//! project option becomes the exact `--flag=value` an equivalent
//! CLI invocation would pass, in the pipeline project's own
//! emission order (`scalar_head` then lists — see
//! `crates/flex-compiler/src/mxmlc/cli/project/argv.rs`) with the flex-only
//! keys slotted beside their CLI-order neighbours. Scalar keys
//! present in `cli_scalars` (set explicitly on the real command
//! line) drop their project value entirely; lists always pass
//! through, ahead of the CLI segment the caller appends.

use std::collections::HashSet;

use super::resolve::ResolvedTarget;
use super::types::CompilerOptions;

fn push_list(argv: &mut Vec<String>, flag: &str, values: &[String]) {
    for value in values {
        argv.push(format!("--{flag}={value}"));
    }
}

fn push_bool(
    argv: &mut Vec<String>,
    flag: &str,
    value: Option<bool>,
    cli: &HashSet<&'static str>,
    key: &'static str,
) {
    if cli.contains(key) {
        return;
    }
    if let Some(value) = value {
        argv.push(format!("--{flag}={value}"));
    }
}

fn push_scalar(
    argv: &mut Vec<String>,
    flag: &str,
    value: Option<&str>,
    cli: &HashSet<&'static str>,
    key: &'static str,
) {
    if cli.contains(key) {
        return;
    }
    if let Some(value) = value {
        argv.push(format!("--{flag}={value}"));
    }
}

fn push_pair(
    argv: &mut Vec<String>,
    flag: &str,
    values: Option<&[i64]>,
    cli: &HashSet<&'static str>,
    key: &'static str,
) {
    if cli.contains(key) {
        return;
    }
    if let Some(values) = values
        && values.len() == 2
    {
        argv.push(format!("--{flag}={},{}", values[0], values[1]));
    }
}

/// Project-layer argv for one resolved target (no main source —
/// the caller appends the file-spec or target main). `output`
/// (the target's own) is emitted unless the CLI set one.
pub(crate) fn options_argv(
    target: &ResolvedTarget,
    cli_scalars: &HashSet<&'static str>,
) -> Vec<String> {
    let opts = &target.compiler;
    let mut argv = scalar_argv(opts, cli_scalars);
    argv.extend(list_argv(opts));
    tail_argv(&mut argv, target, opts, cli_scalars);
    argv
}

/// Load-config plus every scalar (the head, in the pipeline
/// project's emission order).
fn scalar_argv(opts: &CompilerOptions, cli_scalars: &HashSet<&'static str>) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    push_list(&mut argv, "load-config", &opts.load_config);
    push_scalar(
        &mut argv,
        "target-player",
        opts.target_player.as_deref(),
        cli_scalars,
        "target-player",
    );
    push_scalar(
        &mut argv,
        "swf-version",
        opts.swf_version.map(|v| v.to_string()).as_deref(),
        cli_scalars,
        "swf-version",
    );
    push_bool(&mut argv, "debug", opts.debug, cli_scalars, "debug");
    push_bool(
        &mut argv,
        "optimize",
        opts.optimize,
        cli_scalars,
        "optimize",
    );
    push_bool(&mut argv, "strict", opts.strict, cli_scalars, "strict");
    tail_scalars(&mut argv, opts, cli_scalars);
    argv
}

/// The remaining scalars (accessible through `jobs`), in
/// emission order.
fn tail_scalars(
    argv: &mut Vec<String>,
    opts: &CompilerOptions,
    cli_scalars: &HashSet<&'static str>,
) {
    push_bool(
        argv,
        "accessible",
        opts.accessible,
        cli_scalars,
        "accessible",
    );
    push_bool(
        argv,
        "use-network",
        opts.use_network,
        cli_scalars,
        "use-network",
    );
    push_bool(argv, "warnings", opts.warnings, cli_scalars, "warnings");
    push_bool(
        argv,
        "show-actionscript-warnings",
        opts.show_actionscript_warnings,
        cli_scalars,
        "show-actionscript-warnings",
    );
    push_bool(
        argv,
        "show-binding-warnings",
        opts.show_binding_warnings,
        cli_scalars,
        "show-binding-warnings",
    );
    push_bool(
        argv,
        "show-deprecation-warnings",
        opts.show_deprecation_warnings,
        cli_scalars,
        "show-deprecation-warnings",
    );
    push_bool(
        argv,
        "keep-generated-actionscript",
        opts.keep_generated_actionscript,
        cli_scalars,
        "keep-generated-actionscript",
    );
    push_bool(
        argv,
        "static-link-runtime-shared-libraries",
        opts.static_link_runtime_shared_libraries,
        cli_scalars,
        "static-link-runtime-shared-libraries",
    );
    push_bool(
        argv,
        "include-inheritance-dependencies-only",
        opts.include_inheritance_dependencies_only,
        cli_scalars,
        "include-inheritance-dependencies-only",
    );
    push_bool(argv, "benchmark", opts.benchmark, cli_scalars, "benchmark");
    push_scalar(
        argv,
        "resource-bundle-list",
        opts.resource_bundle_list.as_deref(),
        cli_scalars,
        "resource-bundle-list",
    );
    push_pair(
        argv,
        "default-size",
        opts.default_size.as_deref(),
        cli_scalars,
        "default-size",
    );
    push_scalar(
        argv,
        "default-background-color",
        opts.default_background_color
            .map(|v| v.to_string())
            .as_deref(),
        cli_scalars,
        "default-background-color",
    );
    push_scalar(
        argv,
        "default-frame-rate",
        opts.default_frame_rate.map(|v| v.to_string()).as_deref(),
        cli_scalars,
        "default-frame-rate",
    );
    push_pair(
        argv,
        "default-script-limits",
        opts.default_script_limits.as_deref(),
        cli_scalars,
        "default-script-limits",
    );
    push_scalar(argv, "jobs", opts.jobs.as_deref(), cli_scalars, "jobs");
}

/// Every list option, in schema order (lists never drop).
fn list_argv(opts: &CompilerOptions) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    push_list(&mut argv, "source-path", &opts.source_path);
    push_list(&mut argv, "compiler.library-path", &opts.library_path);
    push_list(
        &mut argv,
        "compiler.external-library-path",
        &opts.external_library_path,
    );
    push_list(&mut argv, "locale", &opts.locale);
    push_list(&mut argv, "theme", &opts.theme);
    push_list(&mut argv, "namespace", &opts.namespace);
    push_list(
        &mut argv,
        "runtime-shared-library-path",
        &opts.runtime_shared_library_path,
    );
    push_list(
        &mut argv,
        "runtime-shared-libraries",
        &opts.runtime_shared_libraries,
    );
    push_list(&mut argv, "rsl-domain", &opts.rsl_domain);
    push_list(
        &mut argv,
        "compiler.include-libraries",
        &opts.include_libraries,
    );
    push_list(
        &mut argv,
        "include-resource-bundles",
        &opts.include_resource_bundles,
    );
    push_list(&mut argv, "compiler.define", &opts.defines);
    push_list(&mut argv, "externs", &opts.externs);
    push_list(&mut argv, "includes", &opts.includes);
    push_list(
        &mut argv,
        "compiler.keep-as3-metadata",
        &opts.keep_as3_metadata,
    );
    for frame in &opts.frames {
        let mut value = frame.label.clone();
        for class in &frame.classes {
            value.push(',');
            value.push_str(class);
        }
        argv.push(format!("--frames.frame={value}"));
    }
    argv
}

/// The flex-only scalars and the project-level scalars
/// (flexlib/configname/output) trailing the list section.
fn tail_argv(
    argv: &mut Vec<String>,
    target: &ResolvedTarget,
    opts: &CompilerOptions,
    cli_scalars: &HashSet<&'static str>,
) {
    push_scalar(
        argv,
        "link-report",
        opts.link_report.as_deref(),
        cli_scalars,
        "link-report",
    );
    push_scalar(
        argv,
        "diagnostics-format",
        opts.diagnostics_format.as_deref(),
        cli_scalars,
        "diagnostics-format",
    );
    push_scalar(
        argv,
        "diagnostics-output",
        opts.diagnostics_output.as_deref(),
        cli_scalars,
        "diagnostics-output",
    );
    push_scalar(
        argv,
        "flexlib",
        target.flexlib.as_deref(),
        cli_scalars,
        "flexlib",
    );
    push_scalar(
        argv,
        "configname",
        target.configname.as_deref(),
        cli_scalars,
        "configname",
    );
    push_scalar(
        argv,
        "output",
        target.output.as_deref(),
        cli_scalars,
        "output",
    );
}

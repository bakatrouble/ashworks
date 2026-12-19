//! Project-mode execution for `flex build|check|dump-config`:
//! determine the effective targets (CLI file-spec match, named
//! `--target` selection, or every `[[target]]`), layer the
//! project options under the explicit CLI segment, and compile
//! each target through the shared pipeline (via
//! `crate::flex::run_facade`),
//! sequentially, failing fast. The composition rules mirror
//! the pipeline project's (`docs/workflow/toml-project.md`,
//! "CLI file-spec interaction" / "Execution"), with the
//! discovery deviation documented in `super`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use super::super::args::Command;
use super::exec_targets::{Parts, parts, run_filespec, run_targets};
use super::schema::parse_project_str;
use super::{fail, fail_parse};

/// Scalar keys the explicit CLI set (project values for these
/// drop). TOML-only scalars have no CLI occurrence and are
/// never in this set.
fn insert_if(set: &mut HashSet<&'static str>, key: &'static str, present: bool) {
    if present {
        set.insert(key);
    }
}

fn cli_scalars(parts: &Parts<'_>) -> HashSet<&'static str> {
    let common = parts.common;
    let mut set: HashSet<&'static str> = HashSet::new();
    insert_if(&mut set, "flexlib", common.tokens.flexlib.is_some());
    insert_if(
        &mut set,
        "configname",
        common.tokens.configname.is_some() || common.invocation.air,
    );
    insert_if(&mut set, "output", parts.output.is_some());
    insert_if(
        &mut set,
        "target-player",
        common.target_player.target_player.is_some(),
    );
    insert_if(&mut set, "debug", common.toggles.debug.is_some());
    insert_if(&mut set, "optimize", common.toggles.optimize.is_some());
    insert_if(&mut set, "strict", common.toggles.strict.is_some());
    let compiler_flags = &common.compiler_flags;
    insert_if(&mut set, "accessible", compiler_flags.accessible.is_some());
    insert_if(&mut set, "warnings", compiler_flags.warnings.is_some());
    insert_if(
        &mut set,
        "keep-generated-actionscript",
        compiler_flags.keep_generated_actionscript.is_some(),
    );
    insert_if(
        &mut set,
        "show-actionscript-warnings",
        compiler_flags.show_actionscript_warnings.is_some(),
    );
    insert_if(
        &mut set,
        "show-binding-warnings",
        compiler_flags.show_binding_warnings.is_some(),
    );
    insert_if(
        &mut set,
        "show-deprecation-warnings",
        compiler_flags.show_deprecation_warnings.is_some(),
    );
    insert_if(&mut set, "jobs", compiler_flags.jobs.is_some());
    let defaults = &common.movie_defaults;
    insert_if(&mut set, "use-network", defaults.use_network.is_some());
    insert_if(&mut set, "default-size", defaults.default_size.is_some());
    insert_if(
        &mut set,
        "default-background-color",
        defaults.default_background_color.is_some(),
    );
    insert_if(
        &mut set,
        "default-script-limits",
        defaults.default_script_limits.is_some(),
    );
    insert_if(
        &mut set,
        "default-frame-rate",
        defaults.default_frame_rate.is_some(),
    );
    let remainder = &common.swc_remainder;
    insert_if(
        &mut set,
        "static-link-runtime-shared-libraries",
        remainder.static_link_runtime_shared_libraries.is_some(),
    );
    insert_if(
        &mut set,
        "include-inheritance-dependencies-only",
        remainder.include_inheritance_dependencies_only.is_some(),
    );
    insert_if(&mut set, "benchmark", remainder.benchmark.is_some());
    insert_if(
        &mut set,
        "resource-bundle-list",
        remainder.resource_bundle_list.is_some(),
    );
    insert_if(
        &mut set,
        "swf-version",
        common.output_scalars.swf_version.is_some(),
    );
    insert_if(
        &mut set,
        "link-report",
        common.output_scalars.link_report.is_some(),
    );
    insert_if(
        &mut set,
        "diagnostics-format",
        common.diagnostics.diagnostics_format.is_some(),
    );
    insert_if(
        &mut set,
        "diagnostics-output",
        common.remainder.diagnostics_output.is_some(),
    );
    set
}

/// Run one `flex build|check|dump-config` invocation under the
/// project file at `project_path` (explicit or discovered —
/// [`super::resolve_project_path`] already applied).
pub(crate) fn run_project(
    command: &Command,
    project_path: &Path,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: crate::flex::diag_render::ModernDiag,
) -> ExitCode {
    let Some(parts) = parts(command) else {
        return ExitCode::from(2);
    };
    let shown = project_path.to_string_lossy().into_owned();
    if parts.common.invocation.no_project && parts.common.invocation.project.is_some() {
        return fail(
            &shown,
            "--no-project may not be combined with --project",
            None,
            None,
            stderr,
        );
    }
    let Ok(text) = std::fs::read_to_string(project_path) else {
        return fail(
            &shown,
            &format!("unable to open '{shown}'"),
            None,
            None,
            stderr,
        );
    };
    let project = match parse_project_str(&text) {
        Ok(project) => project,
        Err(error) => return fail_parse(&shown, &error, stderr),
    };
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let project_dir = project_path
        .parent()
        .map_or_else(|| cwd.clone(), Path::to_path_buf);
    let scalars = cli_scalars(&parts);
    let cli_segment = super::super::translate::segment_argv(command);
    let segment = super::super::groups::segment_groups(command);
    let specs = &parts.common.remainder.target;
    let positionals = parts.positionals;
    if !specs.is_empty() && !positionals.is_empty() {
        return fail(
            &shown,
            "--target may not be combined with file-spec arguments",
            None,
            None,
            stderr,
        );
    }
    if !positionals.is_empty() {
        return run_filespec(
            &project,
            &project_dir,
            &cwd,
            &scalars,
            &cli_segment,
            &segment,
            positionals,
            stdout,
            stderr,
            diag,
        );
    }
    run_targets(
        &project,
        &project_dir,
        &shown,
        &parts,
        &scalars,
        &cli_segment,
        &segment,
        specs,
        stdout,
        stderr,
        diag,
    )
}

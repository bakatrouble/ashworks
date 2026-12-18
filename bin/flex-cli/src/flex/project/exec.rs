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
use super::argv::options_argv;
use super::compc::compc_argv_for;
use super::resolve::{ResolvedTarget, absolutize_lexical, apply_selection};
use super::schema::parse_project_str;
use super::types::TargetKind;
use super::{fail, fail_parse};

/// The pieces of a pipeline subcommand this layer needs.
struct Parts<'a> {
    /// Shared flags.
    common: &'a super::super::args::CommonArgs,
    /// Build `-o` (SWF output); `None` for check/dump-config.
    output: Option<&'a str>,
    /// Whether this is the `check` subcommand.
    check: bool,
    /// Positional targets.
    positionals: &'a [String],
}

fn parts(command: &Command) -> Option<Parts<'_>> {
    match command {
        Command::Build(args) => Some(Parts {
            common: &args.common,
            output: args.output.output.as_deref(),
            check: false,
            positionals: &args.targets,
        }),
        Command::Check(args) => Some(Parts {
            common: &args.common,
            output: None,
            check: true,
            positionals: &args.targets,
        }),
        Command::DumpConfig(args) => Some(Parts {
            common: &args.common,
            output: None,
            check: false,
            positionals: &args.targets,
        }),
        Command::Completions(_) | Command::ConvertConfig(_) | Command::Library(_) => None,
    }
}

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
    insert_if(&mut set, "configname", common.tokens.configname.is_some());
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

/// A target carrying only the shared `[compiler]` defaults (a
/// CLI file-spec/supplying the main source, matching no
/// `[[target]]`).
fn defaults_target(
    project: &super::types::ProjectFile,
    project_dir: &Path,
    main: String,
) -> ResolvedTarget {
    ResolvedTarget {
        name: None,
        kind: TargetKind::Application,
        main,
        output: None,
        flexlib: project
            .project
            .flexlib
            .as_deref()
            .map(|v| super::resolve::resolve_path(project_dir, v)),
        configname: project.project.configname.clone(),
        compiler: project.resolved_defaults(project_dir),
    }
}

/// Whether a resolved `main` names an XFL package: `.xfl`/
/// `.fla` archive (extension, case-insensitive) or a loose
/// directory carrying `DOMDocument.xml` — the pipeline
/// producer's detection rule, mirrored here so an explicit
/// `kind = "xfl"` declaration fails at this layer with its
/// own diagnostic instead of the pipeline's file-type error.
fn is_xfl_main(main: &str) -> bool {
    let path = Path::new(main);
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("xfl") || ext.eq_ignore_ascii_case("fla") => true,
        _ => path.is_dir() && path.join("DOMDocument.xml").is_file(),
    }
}

fn shield(argv: &mut Vec<String>, targets: &[String]) {
    if targets.iter().any(|t| t.starts_with('-')) {
        argv.push("--".to_string());
    }
    argv.extend(targets.iter().cloned());
}

/// Run one `flex build|check|dump-config` invocation under the
/// project file at `project_path` (explicit or discovered —
/// [`super::resolve_project_path`] already applied).
pub fn run_project(
    command: &Command,
    project_path: &Path,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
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
            positionals,
            stdout,
            stderr,
        );
    }
    run_targets(
        &project,
        &project_dir,
        &shown,
        &parts,
        &scalars,
        &cli_segment,
        specs,
        stdout,
        stderr,
    )
}

/// CLI file-specs win as the target source: one driver run with
/// the project layer injected underneath the real CLI segment.
/// A spec matching a `[[target]]` main inherits that target's
/// options and output; several positionals delegate the
/// pipeline's own `only one source` rejection untouched.
#[allow(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
fn run_filespec(
    project: &super::types::ProjectFile,
    project_dir: &Path,
    cwd: &Path,
    scalars: &HashSet<&'static str>,
    cli_segment: &[String],
    positionals: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let effective = if positionals.len() == 1 {
        let one_abs = absolutize_lexical(cwd, Path::new(&positionals[0]));
        project
            .resolved_targets(project_dir)
            .into_iter()
            .find(|target| absolutize_lexical(project_dir, Path::new(&target.main)) == one_abs)
            .unwrap_or_else(|| defaults_target(project, project_dir, positionals[0].clone()))
    } else {
        defaults_target(project, project_dir, positionals[0].clone())
    };
    let mut argv = options_argv(&effective, scalars);
    argv.extend(cli_segment.iter().cloned());
    shield(&mut argv, positionals);
    crate::flex::run_facade(
        &argv,
        crate::flex::PipelineKind::Application,
        stdout,
        stderr,
    )
}

/// No CLI file-spec: select targets by `--target <name>` (in
/// project mode the spec names targets, never legacy sources —
/// the pipeline project's rule) or compile every target
/// sequentially, failing fast.
#[allow(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
fn run_targets(
    project: &super::types::ProjectFile,
    project_dir: &Path,
    shown: &str,
    parts: &Parts<'_>,
    scalars: &HashSet<&'static str>,
    cli_segment: &[String],
    selection: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let targets = match apply_selection(project.resolved_targets(project_dir), selection) {
        Ok(targets) => targets,
        Err(message) => return fail(shown, &message, None, None, stderr),
    };
    if targets.is_empty() {
        return fail(
            shown,
            "no [[target]] entries in project file; specify a target file on the command line or add [[target]]",
            None,
            None,
            stderr,
        );
    }
    if targets.len() > 1 && parts.output.is_some() && !parts.check {
        return fail(
            shown,
            "--output may only be used when the project resolves to a single target",
            None,
            None,
            stderr,
        );
    }
    for target in &targets {
        if target.kind == TargetKind::Xfl && !is_xfl_main(&target.main) {
            let shown_name = target.name.as_deref().unwrap_or(&target.main);
            return fail(
                shown,
                &format!(
                    "[[target]] '{shown_name}': kind = \"xfl\" requires main to be an XFL package \
                     (.xfl/.fla archive or a directory containing DOMDocument.xml), got '{}'",
                    target.main
                ),
                None,
                None,
                stderr,
            );
        }
        let code = match target.kind {
            TargetKind::Library => {
                let argv = compc_argv_for(target, cli_segment, scalars);
                crate::flex::run_facade(&argv, crate::flex::PipelineKind::Library, stdout, stderr)
            }
            // XFL targets compile through the application
            // file-spec path, whose producer detects XFL
            // packages (archive extension or DOMDocument.xml).
            TargetKind::Application | TargetKind::Xfl => {
                let mut argv = options_argv(target, scalars);
                argv.extend(cli_segment.iter().cloned());
                argv.push(target.main.clone());
                crate::flex::run_facade(
                    &argv,
                    crate::flex::PipelineKind::Application,
                    stdout,
                    stderr,
                )
            }
        };
        if code != ExitCode::SUCCESS {
            return code;
        }
    }
    ExitCode::SUCCESS
}

//! Per-target execution of project mode (split from `exec` for
//! the layout cap): file-spec and selected-target runs compiled
//! through the typed pipeline groups, with the legacy
//! argv delegation retained for empty-PathBuf rejections.

use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;

use super::super::args::Command;
use super::argv::options_argv;
use super::fail;
use super::resolve::{ResolvedTarget, absolutize_lexical, apply_selection};
use super::types::TargetKind;

/// The pieces of a pipeline subcommand this layer needs.
pub(crate) struct Parts<'a> {
    /// Shared flags.
    pub(crate) common: &'a super::super::args::CommonArgs,
    /// Build `-o` (SWF output); `None` for check/dump-config.
    pub(crate) output: Option<&'a str>,
    /// Whether this is the `check` subcommand.
    pub(crate) check: bool,
    /// Positional targets.
    pub(crate) positionals: &'a [String],
}

pub(crate) fn parts(command: &Command) -> Option<Parts<'_>> {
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
        Command::Completions(_)
        | Command::ConvertConfig(_)
        | Command::Library(_)
        | Command::Fmt(_)
        | Command::Lint(_)
        | Command::Digest(_)
        | Command::Font(_)
        | Command::Deps(_)
        | Command::Locale(_)
        | Command::Asc(_)
        | Command::Doc(_)
        | Command::Debug(_)
        | Command::Inspect(_)
        | Command::Verify(_) => None,
    }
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

fn shield(argv: &mut Vec<String>, targets: &[String]) {
    if targets.iter().any(|t| t.starts_with('-')) {
        argv.push("--".to_string());
    }
    argv.extend(targets.iter().cloned());
}

/// CLI file-specs win as the target source: one driver run with
/// the project layer injected underneath the real CLI segment.
/// A spec matching a `[[target]]` main inherits that target's
/// options and output; several positionals delegate the
/// pipeline's own `only one source` rejection untouched.
#[expect(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
pub(crate) fn run_filespec(
    project: &super::types::ProjectFile,
    project_dir: &Path,
    cwd: &Path,
    scalars: &HashSet<&'static str>,
    cli_segment: &[String],
    segment: &flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs,
    positionals: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: crate::flex::diag_render::ModernDiag,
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
    let diag = diag.with_project_format(effective.compiler.diagnostics_format.as_deref());
    let mut groups = super::groups::options_groups(&effective);
    crate::flex::groups_merge::merge_cli_over(&mut groups, segment);
    groups.file_specs = positionals.to_vec();
    if crate::flex::groups::has_empty_path_field(&groups) {
        let mut argv = options_argv(&effective, scalars);
        argv.extend(cli_segment.iter().cloned());
        shield(&mut argv, positionals);
        return crate::flex::run_facade_app(&argv, stdout, stderr, diag);
    }
    crate::flex::run_typed_app(groups, stdout, stderr, diag)
}

/// No CLI file-spec: select targets by `--target <name>` (in
/// project mode the spec names targets, never legacy sources —
/// the pipeline project's rule) or compile every target
/// sequentially, failing fast.
#[expect(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
pub(crate) fn run_targets(
    project: &super::types::ProjectFile,
    project_dir: &Path,
    shown: &str,
    parts: &Parts<'_>,
    scalars: &HashSet<&'static str>,
    cli_segment: &[String],
    segment: &flex_compiler::mxmlc::cli::config_args::mxmlc_args::MxmlcArgs,
    selection: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    diag: crate::flex::diag_render::ModernDiag,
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
        if target.kind == TargetKind::Xfl && !super::xfl::is_xfl_main(&target.main) {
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
                let diag = diag.with_project_format(target.compiler.diagnostics_format.as_deref());
                let mut base = super::groups::library_base_groups(target);
                let seg = super::groups::segment_lib_groups(segment);
                crate::flex::groups_merge::merge_lib_over(&mut base, &seg);
                crate::flex::run_typed_lib(base, stdout, stderr, diag)
            }
            // XFL targets compile through the application
            // file-spec path, whose producer detects XFL
            // packages (archive extension or DOMDocument.xml).
            TargetKind::Application | TargetKind::Xfl => {
                let diag = diag.with_project_format(target.compiler.diagnostics_format.as_deref());
                let mut groups = super::groups::options_groups(target);
                crate::flex::groups_merge::merge_cli_over(&mut groups, segment);
                groups.file_specs = vec![target.main.clone()];
                if crate::flex::groups::has_empty_path_field(&groups) {
                    let mut argv = options_argv(target, scalars);
                    argv.extend(cli_segment.iter().cloned());
                    argv.push(target.main.clone());
                    crate::flex::run_facade_app(&argv, stdout, stderr, diag)
                } else {
                    crate::flex::run_typed_app(groups, stdout, stderr, diag)
                }
            }
        };
        if code != ExitCode::SUCCESS {
            return code;
        }
    }
    ExitCode::SUCCESS
}

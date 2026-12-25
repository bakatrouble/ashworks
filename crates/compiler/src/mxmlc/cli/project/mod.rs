//! `ashworks.toml` project support for `mxmlc` (new surface; the reference
//! has no TOML project file). A resolved application target is compiled
//! by feeding the equivalent flags through the ordinary driver
//! (`cli::run`); a `library` target routes through `crate::compc::run`
//! with generated compc argv. One invocation per target, sequentially.
//! `--target <name>` (repeatable) selects named targets in project
//! mode only; `--check` composes per target through each target's
//! own runner ("Check mode").
//!
//! Precedence (highest last): baked-in defaults < `flex-config.xml`
//! layers (`-load-config` files, then `<target>-config.xml`) < project
//! `[compiler]` / per-target options < explicit CLI flags. List-valued
//! options concatenate across the project/CLI boundary (Java list-merge
//! semantics); scalar options are replaced by the CLI.

pub mod argv;
pub mod compc;
pub mod convert;
pub mod convert_render;
pub mod convert_xml;
mod helpers;
pub mod resolve;
pub mod schema;
pub mod types;
pub mod watch_proj;

pub use argv::compile_one_argv;
pub use compc::compc_argv;
pub use resolve::TargetConfig;
pub use schema::{ProjectError, parse_project_str};
pub use types::{CompilerOptions, FrameDef, ProjectFile, ProjectSection, TargetDef, TargetKind};

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use clap::Parser as _;

use super::arg_defs::mxmlc_arg_defs::MxmlcArgs;
use argv::{argv_for_target, explicit_scalars};
use ash_config::normalize::normalize_java_flags;
use compc::compc_argv_for_target;
use helpers::{
    defaults_target, discover, open_error, project_error, reconstruct_tokens, strip_project_flag,
};
use resolve::apply_selection;

/// Lexically absolutize `path` against `base` and normalize `.`/`..`
/// components without touching the filesystem.
pub(crate) fn absolutize_lexical(base: &Path, path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::RootDir => out.push(Component::RootDir),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
        }
    }
    out
}

/// Remove every `--project` and `--target` flag (both `--flag value`
/// and `--flag=value` forms) occurring before `--`. In project mode
/// `--target` names selected targets, never legacy multi-target
/// sources, so per-target runs must not see it.
/// Project-mode entry point, called from `cli::run` after the `+token`
/// pre-scan. Returns `Some(code)` when project mode handled the
/// invocation, `None` to fall through to the ordinary driver (help /
/// version, unparseable argv, no project context at all).
pub(crate) fn maybe_run_project(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    custom_tokens: &[(String, String)],
    records: &super::driver_typed::DiagnosticCollector,
) -> Option<ExitCode> {
    let normalized = normalize_java_flags(raw);
    let Ok(parsed) = MxmlcArgs::try_parse_from(
        std::iter::once("mxmlc".to_string()).chain(normalized.iter().cloned()),
    ) else {
        return None;
    };
    let before_dashdash: Vec<&String> = normalized
        .iter()
        .take_while(|token| token.as_str() != "--")
        .collect();
    if parsed.invocation.version
        || !parsed.invocation.help.is_empty()
        || before_dashdash
            .iter()
            .any(|token| token.as_str() == "--help" || token.as_str() == "-help")
    {
        return None;
    }
    let cwd = std::env::current_dir().ok()?;
    // Auto-discovery only when no source file was given (and not the
    // targetless resource-module shape): explicit `--project` always
    // activates project mode.
    let project_path = if let Some(given) = &parsed.invocation.project {
        absolutize_lexical(&cwd, Path::new(given))
    } else {
        if !parsed.file_specs.is_empty() || !parsed.swc_rsl.include_resource_bundles.is_empty() {
            return None;
        }
        discover(&cwd)?
    };
    let project_dir = project_path
        .parent()
        .map_or_else(|| cwd.clone(), Path::to_path_buf);
    let shown = project_path.to_string_lossy().into_owned();
    let explicit = explicit_scalars(&normalized);
    let base = strip_project_flag(&normalized);
    let tokens = reconstruct_tokens(custom_tokens);
    // Watch mode: loop the whole project body over the
    // shared polling engine. Each iteration re-reads the project
    // file and re-runs every selected target through the ordinary
    // runner (with `--watch` stripped from the recursive argv, so
    // per-target compiles stay one-shot); the exit code is the
    // last iteration's aggregate, by the runner's own semantics.
    // Project open/parse failures are iteration failures here:
    // they print like non-watch, keep the process watching the
    // project path, and succeed on the fixing edit.
    if parsed.is_watch_mode() {
        if let Err(code) =
            super::watch::validate_project_watch_composition(&parsed, stdout, stderr, Some(records))
        {
            return Some(code);
        }
        let iter_base = watch_proj::strip_watch_flag(&base);
        // Spec closure (watch): refreshed per baseline.
        return Some(ash_driver::watch::run_watch(
            || {
                watch_proj::project_watch_spec(
                    &parsed,
                    custom_tokens,
                    &project_path,
                    &project_dir,
                    &cwd,
                )
            },
            || {
                run_project_iteration(
                    &project_path,
                    &project_dir,
                    &shown,
                    &cwd,
                    &parsed,
                    &explicit,
                    iter_base.clone(),
                    tokens.clone(),
                    stdout,
                    stderr,
                    records,
                )
            },
        ));
    }
    Some(run_project_iteration(
        &project_path,
        &project_dir,
        &shown,
        &cwd,
        &parsed,
        &explicit,
        base,
        tokens,
        stdout,
        stderr,
        records,
    ))
}

/// One project iteration: read + parse the project file, then run
/// the file-spec or all-targets path. Shared by the one-shot
/// entry and every watch iteration (re-entrant: argv- and
/// file-derived only, no process-global state).
#[expect(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
fn run_project_iteration(
    project_path: &Path,
    project_dir: &Path,
    shown: &str,
    cwd: &Path,
    parsed: &MxmlcArgs,
    explicit: &HashSet<String>,
    base: Vec<String>,
    tokens: Vec<String>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &super::driver_typed::DiagnosticCollector,
) -> ExitCode {
    let Ok(text) = std::fs::read_to_string(project_path) else {
        let given = parsed
            .invocation
            .project
            .as_deref()
            .unwrap_or(shown)
            .to_string();
        return open_error(&given, stdout, stderr, Some(records));
    };
    let project = match parse_project_str(&text) {
        Ok(project) => project,
        Err(error) => {
            return project_error(
                shown,
                &error.message,
                error.line,
                stdout,
                stderr,
                Some(records),
            );
        }
    };
    // `--target` selections already parsed by `MxmlcArgs` (the legacy
    // multi-target field): in project mode they name targets.
    // (`explicit`/`base`/`tokens` arrive as parameters, computed by
    // the entry from the normalized argv.)
    let selection = parsed.output_extras.target.clone();
    if !selection.is_empty() && !parsed.file_specs.is_empty() {
        return project_error(
            shown,
            "--target may not be combined with file-spec arguments",
            None,
            stdout,
            stderr,
            Some(records),
        );
    }
    if !parsed.file_specs.is_empty() {
        return run_filespec(
            &project,
            project_dir,
            cwd,
            parsed,
            explicit,
            base,
            tokens,
            stdout,
            stderr,
            records,
        );
    }
    run_targets(
        &project,
        project_dir,
        shown,
        explicit,
        &base,
        &tokens,
        &selection,
        parsed.is_check_mode(),
        stdout,
        stderr,
        records,
    )
}

/// CLI file-specs win as the target source: one driver run with the
/// project layer injected underneath the real CLI flags. A spec
/// matching a `[[target]]` main inherits that target's options/output.
#[expect(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
fn run_filespec(
    project: &ProjectFile,
    project_dir: &Path,
    cwd: &Path,
    parsed: &MxmlcArgs,
    explicit: &HashSet<String>,
    base: Vec<String>,
    tokens: Vec<String>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &super::driver_typed::DiagnosticCollector,
) -> ExitCode {
    let mut argv = tokens;
    if parsed.file_specs.len() > 1 {
        let target = defaults_target(project, project_dir, parsed.file_specs[0].clone());
        argv.extend(argv_for_target(&target, explicit, false));
        argv.extend(base);
        return super::run_with_records(&argv, stdout, stderr, records);
    }
    let one = &parsed.file_specs[0];
    let one_abs = absolutize_lexical(cwd, Path::new(one));
    let targets = project.resolved_targets(project_dir);
    let effective = targets
        .into_iter()
        .find(|target| absolutize_lexical(project_dir, Path::new(&target.main)) == one_abs)
        .unwrap_or_else(|| defaults_target(project, project_dir, one.clone()));
    argv.extend(argv_for_target(&effective, explicit, false));
    argv.extend(base);
    super::run_with_records(&argv, stdout, stderr, records)
}

/// No CLI file-spec: compile every selected target sequentially
/// (applications through `cli::run`, libraries through
/// `crate::compc::run`), failing fast on the first failure and
/// propagating its exit code verbatim. `--check` changes only the
/// per-target mode (each target's own runner checks; the flag
/// rides in `base` to both runners): aggregation stays fail-fast,
/// and the multi-target `--output` guard is relaxed because check
/// mode writes nothing for `-output` to collide over.
#[expect(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
fn run_targets(
    project: &ProjectFile,
    project_dir: &Path,
    shown: &str,
    explicit: &HashSet<String>,
    base: &[String],
    tokens: &[String],
    selection: &[String],
    check: bool,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    records: &super::driver_typed::DiagnosticCollector,
) -> ExitCode {
    let targets = match apply_selection(project.resolved_targets(project_dir), selection) {
        Ok(targets) => targets,
        Err(message) => {
            return project_error(shown, &message, None, stdout, stderr, Some(records));
        }
    };
    if targets.is_empty() {
        return project_error(
            shown,
            "no [[target]] entries in project file; specify a target file on the command line or add [[target]]",
            None,
            stdout,
            stderr,
            Some(records),
        );
    }
    if targets.len() > 1 && explicit.contains("output") && !check {
        return project_error(
            shown,
            "--output may only be used when the project resolves to a single target",
            None,
            stdout,
            stderr,
            Some(records),
        );
    }
    for target in &targets {
        let code = match target.kind {
            TargetKind::Library => {
                let argv = compc_argv_for_target(target, explicit, base);
                crate::compc::run_with_records(&argv, stdout, stderr, records)
            }
            TargetKind::Application => {
                let mut argv = tokens.to_owned();
                argv.extend(argv_for_target(target, explicit, false));
                argv.extend(base.to_owned());
                argv.push(target.main.clone());
                super::run_with_records(&argv, stdout, stderr, records)
            }
        };
        if code != ExitCode::SUCCESS {
            return code;
        }
    }
    ExitCode::SUCCESS
}

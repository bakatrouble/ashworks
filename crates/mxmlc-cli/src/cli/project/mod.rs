//! `flex.toml` project support for `mxmlc` (new surface; the reference
//! has no TOML project file). A resolved application target is compiled
//! by feeding the equivalent flags through the ordinary driver
//! (`cli::run`); a `library` target routes through `compc_cli::run`
//! with generated compc argv. One invocation per target, sequentially.
//! `--target <name>` (repeatable) selects named targets in project
//! mode only; see `docs/workflow/toml-project.md`.
//!
//! Precedence (highest last): baked-in defaults < `flex-config.xml`
//! layers (`-load-config` files, then `<target>-config.xml`) < project
//! `[compiler]` / per-target options < explicit CLI flags. List-valued
//! options concatenate across the project/CLI boundary (Java list-merge
//! semantics); scalar options are replaced by the CLI. See
//! `docs/workflow/toml-project.md`.

pub mod argv;
pub mod compc;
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

use super::config_args::mxmlc_args::MxmlcArgs;
use super::help::{HELP_SUFFIX, start_message};
use argv::{argv_for_target, explicit_scalars};
use compc::compc_argv_for_target;
use flex_config::normalize::normalize_java_flags;
use resolve::apply_selection;
use resolve::resolve_path;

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
fn strip_project_flag(normalized: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(normalized.len());
    let mut iter = normalized.iter().peekable();
    let mut after_dashdash = false;
    while let Some(token) = iter.next() {
        if after_dashdash {
            out.push(token.clone());
            continue;
        }
        if token == "--" {
            after_dashdash = true;
            out.push(token.clone());
            continue;
        }
        if token == "--project" || token == "--target" {
            iter.next();
            continue;
        }
        if token.starts_with("--project=") || token.starts_with("--target=") {
            continue;
        }
        out.push(token.clone());
    }
    out
}

/// Nearest `flex.toml` at or above `cwd`, if any.
fn discover(cwd: &Path) -> Option<PathBuf> {
    cwd.ancestors()
        .map(|dir| dir.join("flex.toml"))
        .find(|candidate| candidate.is_file())
}

fn open_error(
    shown: &str,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let _ = write!(stdout, "{}", start_message());
    let _ = write!(
        stderr,
        "command line: Error: unable to open '{shown}'\n{HELP_SUFFIX}"
    );
    ExitCode::from(1)
}

fn project_error(
    shown: &str,
    message: &str,
    line: Option<usize>,
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let _ = write!(stdout, "{}", start_message());
    match line {
        Some(line) => {
            let _ = writeln!(stderr, "{shown}({line}): Error: {message}");
        }
        None => {
            let _ = writeln!(stderr, "{shown}: Error: {message}");
        }
    }
    ExitCode::from(1)
}

/// Re-emit `+name=value` token definitions stripped by the outer
/// pre-scan, so recursive per-target runs see the same token context.
fn reconstruct_tokens(custom_tokens: &[(String, String)]) -> Vec<String> {
    custom_tokens
        .iter()
        .map(|(name, value)| format!("+{name}={value}"))
        .collect()
}

/// A target carrying only the shared `[compiler]` defaults (used when a
/// CLI file-spec supplies the main source and matches no `[[target]]`).
fn defaults_target(project: &ProjectFile, project_dir: &Path, main: String) -> TargetConfig {
    TargetConfig {
        name: None,
        kind: TargetKind::Application,
        main,
        output: None,
        flexlib: project
            .project
            .flexlib
            .as_deref()
            .map(|v| resolve_path(project_dir, v)),
        compiler: project.resolved_defaults(project_dir),
    }
}

/// Project-mode entry point, called from `cli::run` after the `+token`
/// pre-scan. Returns `Some(code)` when project mode handled the
/// invocation, `None` to fall through to the ordinary driver (help /
/// version, unparseable argv, no project context at all).
pub fn maybe_run_project(
    raw: &[String],
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
    custom_tokens: &[(String, String)],
) -> Option<ExitCode> {
    let normalized = normalize_java_flags(raw);
    let Ok(parsed) = MxmlcArgs::try_parse_from(
        std::iter::once("mxmlc-cli".to_string()).chain(normalized.iter().cloned()),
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
    // Watch mode (slice 3): loop the whole project body over the
    // shared polling engine. Each iteration re-reads the project
    // file and re-runs every selected target through the ordinary
    // runner (with `--watch` stripped from the recursive argv, so
    // per-target compiles stay one-shot); the exit code is the
    // last iteration's aggregate, by the runner's own semantics.
    // Project open/parse failures are iteration failures here:
    // they print like non-watch, keep the process watching the
    // project path, and succeed on the fixing edit.
    if parsed.is_watch_mode() {
        if let Err(code) = super::watch::validate_project_watch_composition(&parsed, stdout, stderr)
        {
            return Some(code);
        }
        let iter_base = watch_proj::strip_watch_flag(&base);
        // Spec closure (watch slice 4): refreshed per baseline.
        return Some(flex_compiler_core::watch::run_watch(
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
                run_project_body(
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
                )
            },
        ));
    }
    Some(run_project_body(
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
    ))
}

/// One project iteration: read + parse the project file, then run
/// the file-spec or all-targets path. Shared by the one-shot
/// entry and every watch iteration (re-entrant: argv- and
/// file-derived only, no process-global state).
#[allow(
    clippy::too_many_arguments,
    reason = "one context bundle, few call sites"
)]
fn run_project_body(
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
) -> ExitCode {
    let Ok(text) = std::fs::read_to_string(project_path) else {
        let given = parsed
            .invocation
            .project
            .as_deref()
            .unwrap_or(shown)
            .to_string();
        return open_error(&given, stdout, stderr);
    };
    let project = match parse_project_str(&text) {
        Ok(project) => project,
        Err(error) => {
            return project_error(shown, &error.message, error.line, stdout, stderr);
        }
    };
    // `--target` selections already parsed by `MxmlcArgs` (the legacy
    // multi-target field): in project mode they name targets.
    // (`explicit`/`base`/`tokens` arrive as parameters, computed by
    // the entry from the normalized argv.)
    let selection = parsed.output_extras.target.clone();
    if !selection.is_empty() && !parsed.file_specs.is_empty() {
        return project_error(
            &shown,
            "--target may not be combined with file-spec arguments",
            None,
            stdout,
            stderr,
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
        stdout,
        stderr,
    )
}

/// CLI file-specs win as the target source: one driver run with the
/// project layer injected underneath the real CLI flags. A spec
/// matching a `[[target]]` main inherits that target's options/output.
#[allow(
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
) -> ExitCode {
    let mut argv = tokens;
    if parsed.file_specs.len() > 1 {
        let target = defaults_target(project, project_dir, parsed.file_specs[0].clone());
        argv.extend(argv_for_target(&target, explicit, false));
        argv.extend(base);
        return super::run(&argv, stdout, stderr);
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
    super::run(&argv, stdout, stderr)
}

/// No CLI file-spec: compile every selected target sequentially
/// (applications through `cli::run`, libraries through
/// `compc_cli::run`), failing fast on the first failure and
/// propagating its exit code verbatim.
#[allow(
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
    stdout: &mut dyn std::fmt::Write,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    let targets = match apply_selection(project.resolved_targets(project_dir), selection) {
        Ok(targets) => targets,
        Err(message) => return project_error(shown, &message, None, stdout, stderr),
    };
    if targets.is_empty() {
        return project_error(
            shown,
            "no [[target]] entries in project file; specify a target file on the command line or add [[target]]",
            None,
            stdout,
            stderr,
        );
    }
    if targets.len() > 1 && explicit.contains("output") {
        return project_error(
            shown,
            "--output may only be used when the project resolves to a single target",
            None,
            stdout,
            stderr,
        );
    }
    for target in &targets {
        let code = match target.kind {
            TargetKind::Library => {
                let argv = compc_argv_for_target(target, explicit, base);
                compc_cli::run(&argv, stdout, stderr)
            }
            TargetKind::Application => {
                let mut argv = tokens.to_owned();
                argv.extend(argv_for_target(target, explicit, false));
                argv.extend(base.to_owned());
                argv.push(target.main.clone());
                super::run(&argv, stdout, stderr)
            }
        };
        if code != ExitCode::SUCCESS {
            return code;
        }
    }
    ExitCode::SUCCESS
}

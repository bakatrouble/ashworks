//! `ashworks.toml` project definition for the modern (`ashworks`) CLI.
//!
//! `ashworks build|check|dump-config` consume the project file here
//! instead of forwarding `--project` to the pipeline: the modern
//! schema is a superset of the pipeline project's
//!  — its flex-only keys
//! (`include-resource-bundles`, `rsl-domain`,
//! `include-inheritance-dependencies-only`, `benchmark`,
//! `resource-bundle-list`, `link-report`,
//! `diagnostics-*`, `[project] configname`) are unknown keys to
//! the pipeline parser, so forwarding the file would fail.
//! Compilation itself still delegates per target to the shared
//! pipeline (`flex_compiler::mxmlc::cli::run`, and `flex_compiler::compc::run` for
//! `library` targets) with generated argv.
//!
//! ## Discovery
//!
//! - An explicit `--project <file>` always activates the layer
//!   (resolved against the cwd when relative).
//! - Otherwise the nearest `ashworks.toml` at or above the cwd is
//!   used — for `build`/`check`/`dump-config` alike, and even
//!   when a positional target is given (a deliberate deviation
//!   from the pipeline's no-file-spec-only discovery: under
//!   `ashworks` the project layer is the modern default, and a
//!   positional then matches a `[[target]]` by `main` or takes
//!   the `[compiler]` defaults, exactly as the pipeline's
//!   explicit-`--project` file-spec mode does).
//! - `--no-project` disables discovery (an explicit `--project`
//!   combined with it is an error). `--project`/`--no-project`
//!   never apply to `completions` or `convert-config`.
//!
//! ## Precedence (highest wins last)
//!
//! 1. Baked-in defaults.
//! 2. `flex-config.xml` layers (the pipeline's own handling:
//!    `--load-config` files or the default
//!    `${flexlib}/${configname}-config.xml`, then the optional
//!    `<main>-config.xml` next to the main source).
//! 3. Project layer: `[compiler]` defaults under the matched
//!    target's `compiler` table (target wins scalars; lists
//!    concatenate defaults-first, then target).
//! 4. Explicit CLI flags: a CLI scalar drops the project scalar
//!    entirely; CLI lists concatenate after the project lists.
//!    This is the pipeline project's rule, inherited unchanged —
//!    the project layer is injected ahead of the CLI flags, so
//!    it beats layer 2 for scalars and lists alike.
//!
//! ## Converter
//!
//! `ashworks convert-config` delegates to the pipeline's
//! `--convert-config` converter (
//! "Converter"): layered `flex-config.xml` documents become one
//! `ashworks.toml` in the pipeline schema, which this layer parses
//! unchanged. Elements with no TOML key are warned about and
//! omitted by the converter itself; see that document for the
//! mapping and its limits.

pub mod argv;
pub mod exec;
pub(crate) mod exec_targets;
pub(crate) mod groups;
pub mod resolve;
pub mod schema;
pub mod types;
pub mod validate;
pub(crate) mod xfl;

pub use resolve::ResolvedTarget;
pub use schema::{ProjectError, parse_project_str};
pub use types::{CompilerOptions, FrameDef, ProjectFile, ProjectSection, TargetDef, TargetKind};

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use resolve::absolutize_lexical;

/// Nearest `ashworks.toml` at or above `start`, if any.
#[must_use]
pub fn discover_project_from(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|dir| dir.join("ashworks.toml"))
        .find(|candidate| candidate.is_file())
}

/// The project file in play for one invocation: the explicit
/// `--project` (absolutized against `cwd`) when given, else the
/// discovered file unless `--no-project` was passed.
pub(crate) fn resolve_project_path(
    explicit: Option<&str>,
    no_project: bool,
    cwd: &Path,
) -> Option<PathBuf> {
    if let Some(given) = explicit {
        return Some(absolutize_lexical(cwd, Path::new(given)));
    }
    if no_project {
        return None;
    }
    discover_project_from(cwd)
}

/// Render a project-layer error in the `ashworks` shape
/// (`flex: {path}({line}:{col}): error: {message}` on stderr,
/// exit 2 — the clap convention for errors on `ashworks`'s own
/// surface) and return the exit code.
pub(crate) fn fail(
    shown: &str,
    message: &str,
    line: Option<usize>,
    column: Option<usize>,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    match (line, column) {
        (Some(line), Some(column)) => {
            let _ = writeln!(
                stderr,
                "ashworks: {shown}({line}:{column}): error: {message}"
            );
        }
        (Some(line), None) => {
            let _ = writeln!(stderr, "ashworks: {shown}({line}): error: {message}");
        }
        _ => {
            let _ = writeln!(stderr, "ashworks: {shown}: error: {message}");
        }
    }
    ExitCode::from(2)
}

/// [`fail`] for a [`ProjectError`] (span location included).
pub(crate) fn fail_parse(
    shown: &str,
    error: &ProjectError,
    stderr: &mut dyn std::fmt::Write,
) -> ExitCode {
    fail(shown, &error.message, error.line, error.column, stderr)
}

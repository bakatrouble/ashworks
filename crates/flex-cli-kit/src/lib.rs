//! `flex-cli-kit`: the shared runtime every command-line tool
//! in this workspace is built on (FLEX-302, cli C1 of
//! `docs/workflow/arch-review-cli.md` section 3.3).
//!
//! One tool signature ([`Invocation`] in, [`ExitCode`] out),
//! one exit-code vocabulary with the Java-compatible numbers,
//! one diagnostics [`Reporter`], the shared flag helpers
//! (`-jobs` value semantics, `-help` keyword collection), and
//! the `CommandLineConfigurator.usage` help engine driven by
//! per-tool data tables ([`help::HelpTable`]). Tool logic
//! lives in library crates (e.g. `flex-digest`,
//! `flex-fontswf`, `flex-swc-deps`, `flex-copylocale`); the
//! historical binaries are thin mains over
//! [`run_main`]. The legacy `fmt::Write`/`i32` tools still
//! inside `flex-sdk-cli` (`mxmlc`, `compc`, `asc`, `asdoc`,
//! `fdb`) keep their signatures until their own kit ports;
//! this crate is the migration target, not yet their runtime.

pub mod exit_code;
pub mod flags;
pub mod format_text;
pub mod help;
pub mod invocation;
pub mod pool;
pub mod report;
pub mod text_io;

pub use exit_code::ExitCode;
pub use invocation::{Env, Invocation, run_main};
pub use report::{
    ByteSpan, Diagnostic, ReportFormat, Reporter, Severity, SpanLabel, color_enabled_for_stderr,
    render_diagnostic, render_short, resolve_color,
};

//! The one tool invocation shape: arguments (without
//! argv[0]), the two output streams, and the environment
//! view. Replaces the legacy `(&[String], &mut dyn
//! fmt::Write, &mut dyn fmt::Write) -> i32` signatures (and
//! their `fmt`↔`io` writer adapters) for ported tools.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;

use crate::exit_code::ExitCode;
use crate::report::{ReportFormat, Reporter};

/// One tool run: argv, streams and environment.
pub struct Invocation<'a> {
    args: Vec<OsString>,
    stdout: &'a mut dyn std::io::Write,
    stderr: &'a mut dyn std::io::Write,
    env: Env,
    /// Diagnostics format for [`Invocation::reporter`]
    /// (legacy `JavaText` unless the embedding front end —
    /// the modern `flex` CLI — sets a modern format).
    report_format: ReportFormat,
    /// Pretty-rendering color switch (terminal + no
    /// `NO_COLOR`; see `report::resolve_color`).
    color: bool,
}

impl<'a> Invocation<'a> {
    /// An invocation over the process environment.
    pub fn new(
        args: Vec<OsString>,
        stdout: &'a mut dyn std::io::Write,
        stderr: &'a mut dyn std::io::Write,
    ) -> Self {
        Self {
            args,
            stdout,
            stderr,
            env: Env::default(),
            report_format: ReportFormat::default(),
            color: false,
        }
    }

    /// An invocation with an explicit [`Env`] view.
    #[must_use]
    pub fn with_env(
        args: Vec<OsString>,
        stdout: &'a mut dyn std::io::Write,
        stderr: &'a mut dyn std::io::Write,
        env: Env,
    ) -> Self {
        Self {
            args,
            stdout,
            stderr,
            env,
            report_format: ReportFormat::default(),
            color: false,
        }
    }

    /// Set the diagnostics format (and pretty color
    /// switch) reporters from this invocation render in.
    /// Legacy mains never call this and keep `JavaText`.
    pub fn set_report_format(&mut self, format: ReportFormat, color: bool) {
        self.report_format = format;
        self.color = color;
    }

    /// The diagnostics format reporters render in.
    #[must_use]
    pub const fn report_format(&self) -> ReportFormat {
        self.report_format
    }

    /// The raw arguments (without argv[0]).
    #[must_use]
    pub fn args(&self) -> &[OsString] {
        &self.args
    }

    /// Arguments as lossy strings. This is the conversion the
    /// legacy mains already applied (`args_os` + `to_string_lossy`
    /// for the tools that specified it); tool-internal parsers
    /// keep working on `String` slices exactly as before.
    #[must_use]
    pub fn arg_strings(&self) -> Vec<String> {
        self.args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    /// The environment view.
    #[must_use]
    pub fn env(&self) -> &Env {
        &self.env
    }

    /// The stdout stream.
    pub fn stdout(&mut self) -> &mut dyn std::io::Write {
        self.stdout
    }

    /// The stderr stream.
    pub fn stderr(&mut self) -> &mut dyn std::io::Write {
        self.stderr
    }

    /// A diagnostics reporter over this invocation's streams.
    pub fn reporter(&mut self) -> Reporter<'_> {
        Reporter::with_format_and_color(
            &mut *self.stdout,
            &mut *self.stderr,
            self.report_format,
            self.color,
        )
    }
}

/// The environment view of an invocation: explicit overrides
/// (tests, embeddings) over the process environment. Tools
/// whose legacy code read the process environment deep in
/// their config machinery keep doing so; the entry points
/// that resolve the tool's own environment (`$FLEX_HOME`,
/// `$PLAYERGLOBAL_HOME`, ...) go through this view, which by
/// default delegates to the real environment unchanged.
#[derive(Debug, Clone, Default)]
pub struct Env {
    overrides: HashMap<String, OsString>,
    cwd: Option<PathBuf>,
}

impl Env {
    /// The process-environment view (no overrides).
    #[must_use]
    pub fn process() -> Self {
        Self::default()
    }

    /// Override one variable (builder style).
    #[must_use]
    pub fn with_var(mut self, name: impl Into<String>, value: impl Into<OsString>) -> Self {
        self.overrides.insert(name.into(), value.into());
        self
    }

    /// Override the working directory (builder style).
    #[must_use]
    pub fn with_cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    /// Set one variable override.
    pub fn set_var(&mut self, name: impl Into<String>, value: impl Into<OsString>) {
        self.overrides.insert(name.into(), value.into());
    }

    /// Set the working-directory override.
    pub fn set_cwd(&mut self, cwd: impl Into<PathBuf>) {
        self.cwd = Some(cwd.into());
    }

    /// Remove a variable override (process value shows through).
    pub fn remove_var(&mut self, name: &str) {
        self.overrides.remove(name);
    }

    /// The variable's value: override first, then the process
    /// environment. `None` when unset (or non-UTF-8 without an
    /// override).
    #[must_use]
    pub fn var(&self, name: &str) -> Option<String> {
        self.var_os(name)
            .map(|value| value.to_string_lossy().into_owned())
    }

    /// The variable's raw value: override first, then the
    /// process environment.
    #[must_use]
    pub fn var_os(&self, name: &str) -> Option<OsString> {
        match self.overrides.get(name) {
            Some(value) => Some(value.clone()),
            None => std::env::var_os(name),
        }
    }

    /// Whether the variable is set (override or process).
    #[must_use]
    pub fn is_set(&self, name: &str) -> bool {
        self.var_os(name).is_some()
    }

    /// The working directory: the override, else the process
    /// cwd, else `"."` (the legacy tools' fallback shape).
    #[must_use]
    pub fn cwd(&self) -> PathBuf {
        match &self.cwd {
            Some(cwd) => cwd.clone(),
            None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        }
    }
}

/// The thin-main entry: collect real `argv[1..]` and real
/// stdio, run the tool, return its code as a process
/// `ExitCode`. Post-run hooks that need the streams after the
/// tool returns (the `FLEX_IDS_STATS` measurement line) wrap
/// the tool function instead of using this directly.
pub fn run_main<F>(tool: F) -> std::process::ExitCode
where
    F: FnOnce(&mut Invocation<'_>) -> ExitCode,
{
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let mut invocation = Invocation::new(args, &mut stdout, &mut stderr);
    let code = tool(&mut invocation);
    // Flush best-effort: the legacy mains never checked
    // write failures on the way out either.
    let _ = stdout.flush();
    let _ = stderr.flush();
    code.into()
}

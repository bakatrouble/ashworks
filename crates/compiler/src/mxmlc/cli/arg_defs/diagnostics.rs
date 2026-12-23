//! Diagnostics extras (`mxmlc`-only remainder, defined once via
//! `#[derive(FlexConfig)]`): the port-only `--check`/`--watch` flags
//! and `--diagnostics-output` as `Option<PathBuf>`. The shared
//! `--diagnostics-format` field lives in
//! `ash_config::defs::Diagnostics` (slice 3a); `compc` defines
//! the same `--check` flag (same semantics, defined in its own
//! diagnostics remainder) and `--diagnostics-output` itself as
//! `Option<String>` (the `PathBuf` parser rejects an empty value,
//! the `String` parser accepts it).

use std::path::PathBuf;

use ash_config_derive::FlexConfig;

/// Port-only check mode and the diagnostics-output file.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct DiagnosticsExtras {
    /// Check only (port-only): full diagnostics, no SWF/link/output
    /// writes.
    #[flex(compat = "check", value_name = "bool")]
    pub check: Option<bool>,

    /// Watch mode (port-only `--watch`): compile once, then poll the
    /// watched inputs and recompile on change until interrupted
    /// ("Watch mode").
    #[flex(compat = "watch", value_name = "bool")]
    pub watch: Option<bool>,

    /// Structured diagnostics file (default stdout; json/sarif only).
    #[flex(compat = "diagnostics-output", value_name = "filename")]
    pub diagnostics_output: Option<PathBuf>,

    /// Error cap (port-only `--max-errors=<n>`): absent keeps the
    /// reference cap (`CompilerAPI.tooManyErrors`, errorCount > 100
    /// stops the compile); `0` lifts it (every unit is attempted
    /// and every error surfaces); any other value replaces the cap.
    #[flex(compat = "max-errors", value_name = "n")]
    pub max_errors: Option<String>,
}

impl DiagnosticsExtras {
    /// Effective `--check` mode (`--check=false` is a normal compile).
    #[must_use]
    pub fn is_check_mode(&self) -> bool {
        self.check.unwrap_or(false)
    }

    /// Effective `--watch` mode (`--watch=false` is a normal compile).
    #[must_use]
    pub fn is_watch_mode(&self) -> bool {
        self.watch.unwrap_or(false)
    }

    /// Effective driver error cap: absent = 100 (the reference
    /// `tooManyErrors` cap), `0` = unlimited, otherwise the parsed
    /// value. An invalid value falls back to 100 here; the CLI
    /// validation dress-rejects it before compiling.
    #[must_use]
    pub fn effective_max_errors(&self) -> usize {
        match self
            .max_errors
            .as_deref()
            .and_then(|raw| raw.trim().parse::<usize>().ok())
        {
            None => 100,
            Some(0) => usize::MAX,
            Some(n) => n,
        }
    }
}

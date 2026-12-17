//! Diagnostics extras (`mxmlc`-only remainder, defined once via
//! `#[derive(FlexConfig)]`): the port-only `--check`/`--watch` flags
//! and `--diagnostics-output` as `Option<PathBuf>`. The shared
//! `--diagnostics-format` field lives in
//! `flex_config::defs::Diagnostics` (slice 3a); `compc` defines
//! the same `--check` flag (same semantics, defined in its own
//! diagnostics remainder) and `--diagnostics-output` itself as
//! `Option<String>` (the `PathBuf` parser rejects an empty value,
//! the `String` parser accepts it).

use std::path::PathBuf;

use flex_config_derive::FlexConfig;

/// Port-only check mode and the diagnostics-output file.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct DiagnosticsExtras {
    /// Check only (port-only): full diagnostics, no SWF/link/output
    /// writes (see `docs/workflow/check-mode.md`).
    #[flex(compat = "check", value_name = "bool")]
    pub check: Option<bool>,

    /// Watch mode (port-only `--watch`): compile once, then poll the
    /// watched inputs and recompile on change until interrupted
    /// (see `docs/workflow/incremental.md`, "Watch mode").
    #[flex(compat = "watch", value_name = "bool")]
    pub watch: Option<bool>,

    /// Structured diagnostics file (default stdout; json/sarif only).
    #[flex(compat = "diagnostics-output", value_name = "filename")]
    pub diagnostics_output: Option<PathBuf>,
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
}

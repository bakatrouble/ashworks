//! Diagnostics/check group (defined once via `#[derive(FlexConfig)]`).

use std::path::PathBuf;

use flex_config_derive::FlexConfig;

/// Check mode and structured-diagnostics flags.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Diagnostics {
    /// Check only (port-only): full diagnostics, no SWF/link/output
    /// writes (see `docs/workflow/check-mode.md`).
    #[flex(compat = "check", value_name = "bool")]
    pub check: Option<bool>,

    /// Diagnostics format: `text` (default), `json` or `sarif`.
    #[flex(compat = "diagnostics-format", value_name = "format", possible = ["text", "json", "sarif"])]
    pub diagnostics_format: Option<String>,

    /// Structured diagnostics file (default stdout; json/sarif only).
    #[flex(compat = "diagnostics-output", value_name = "filename")]
    pub diagnostics_output: Option<PathBuf>,
}

impl Diagnostics {
    /// Effective `--check` mode (`--check=false` is a normal compile).
    #[must_use]
    pub fn is_check_mode(&self) -> bool {
        self.check.unwrap_or(false)
    }
}

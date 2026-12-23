//! `compc` diagnostics remainder (defined once via
//! `#[derive(FlexConfig)]`): the port-only `--check` flag (same
//! spelling/semantics as `mxmlc`; see
//!) and `--diagnostics-output` as
//! `Option<String>`. The shared `--diagnostics-format` field
//! lives in `ash_config::defs::Diagnostics`; `-output` stays
//! per-consumer because `mxmlc`'s `Option<PathBuf>` rejects an
//! empty value while `Option<String>` accepts it (a
//! probe evidence, pinned in `config_parse`).

use ash_config_derive::FlexConfig;

/// Check mode and the structured-diagnostics destination.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct DiagnosticsRemainder {
    /// Check only (port-only): full diagnostics, no SWC/link/size
    /// report writes.
    #[flex(compat = "check", value_name = "bool")]
    pub check: Option<bool>,

    /// Structured diagnostics destination file (default stdout).
    #[flex(compat = "diagnostics-output", value_name = "filename")]
    pub diagnostics_output: Option<String>,
}

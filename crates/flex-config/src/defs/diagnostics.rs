//! Structured-diagnostics group (shared `mxmlc`/`compc`
//! definition): the Rust-port `--diagnostics-format` extension
//! flag, identical in both drivers (possible values
//! `text`/`json`/`sarif`). The port-only mxmlc `--check` flag is
//! not part of this group (it stays in `mxmlc-cli`: `compc`
//! rejects `--check` as unknown), and `--diagnostics-output`
//! stays per-consumer for the same type reason as link-report:
//! `mxmlc`'s `Option<PathBuf>` rejects an empty value while
//! `compc`'s `Option<String>` accepts it.

use flex_config_derive::FlexConfig;

/// Structured-diagnostics flags shared by both CLIs.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Diagnostics {
    /// Diagnostics format: `text` (default), `json` or `sarif`.
    #[flex(compat = "diagnostics-format", value_name = "format", possible = ["text", "json", "sarif"])]
    pub diagnostics_format: Option<String>,
}

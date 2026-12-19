//! Structured-diagnostics group (shared `mxmlc`/`compc`
//! definition): the Rust-port `--diagnostics-format` extension
//! flag, identical in both drivers (possible values
//! `text`/`json`/`sarif`/`pretty`/`short`). `pretty`/`short`
//! are the modern `flex` renderings (FLEX-325): the
//! compatibility drivers accept them and keep legacy text
//! (their contract), while the modern front end intercepts
//! the captured text and re-renders it. The port-only mxmlc `--check` flag is
//! not part of this group (it stays in `mxmlc-cli`: `compc`
//! rejects `--check` as unknown), and `--diagnostics-output`
//! stays per-consumer for the same type reason as link-report:
//! `mxmlc`'s `Option<PathBuf>` rejects an empty value while
//! `compc`'s `Option<String>` accepts it.

use flex_config_derive::FlexConfig;

/// Structured-diagnostics flags shared by both CLIs.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Diagnostics {
    /// Diagnostics format: `text` (default), `json`, `sarif`,
    /// or the modern `pretty`/`short` renderings.
    #[flex(compat = "diagnostics-format", value_name = "format", possible = ["text", "json", "sarif", "pretty", "short"])]
    pub diagnostics_format: Option<String>,
}

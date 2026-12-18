//! `compc`-only output remainder (defined once via
//! `#[derive(FlexConfig)]`): `-directory` (Java `-directory`,
//! `CompcConfiguration.cfgDirectory`), `-size-report`, and
//! `-link-report` as `Option<String>`. The shared
//! `-output`/`-target-player` fields live in
//! `flex_config::defs::{OutputFile, TargetPlayer}`; `-link-report` stays
//! per-consumer because `mxmlc`'s `Option<PathBuf>` rejects an
//! empty `--link-report=` value while `Option<String>` accepts
//! it (slice-3a probe evidence, pinned in `config_parse`).

use flex_config_derive::FlexConfig;

/// Directory mode and size report.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct OutputRemainder {
    /// Write an SWC directory instead of an archive (Java `-directory`).
    #[flex(compat = "directory", value_name = "bool")]
    pub directory: Option<bool>,

    /// Size report destination (Java `-size-report`).
    #[flex(compat = "size-report", value_name = "filename")]
    pub size_report: Option<String>,

    /// Link report destination (Java `-link-report`).
    #[flex(compat = "link-report", value_name = "filename")]
    pub link_report: Option<String>,
}

//! Output extras (`mxmlc`-only remainder, defined once via
//! `#[derive(FlexConfig)]`): `-swf-version`, `-dump-config`, and
//! the port-only multi-target `--target` spec, plus `-link-report`
//! as `Option<PathBuf>`. The shared `-output` / `-target-player`
//! fields live in `flex_config::defs::{OutputFile, TargetPlayer}` (slice 3a);
//! `compc` rejects the three `mxmlc`-only fields here as unknown
//! variables, and defines `-link-report` itself as
//! `Option<String>` (the `PathBuf` parser rejects an empty
//! `--link-report=` value, the `String` parser accepts it).

use std::path::PathBuf;

use flex_config_derive::FlexConfig;

/// `mxmlc`-only output flags.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct OutputExtras {
    /// SWF version (Java `-swf-version`).
    #[flex(compat = "swf-version", value_name = "version")]
    pub swf_version: Option<String>,

    /// Write the resolved configuration to this file and exit 0.
    #[flex(compat = "dump-config", value_name = "filename")]
    pub dump_config: Option<PathBuf>,

    /// Write a link report to this file (Java `-link-report`).
    /// Structural stub: script/def/dep coverage only, not reference-compatible.
    #[flex(compat = "link-report", value_name = "filename")]
    pub link_report: Option<PathBuf>,

    /// Multi-target spec `<source>[=<output>]` (repeatable; port-only
    /// multi-target mode). Any `--target` enables multi-target mode;
    /// bare file-specs keep single-target behavior.
    #[flex(compat = "target", value_name = "source[=output]")]
    pub target: Vec<String>,
}

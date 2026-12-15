//! Output/target group (defined once via `#[derive(FlexConfig)]`).

use std::path::PathBuf;

use flex_config_derive::FlexConfig;

/// Output and target-version flags.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct OutputTarget {
    /// Output file (Java `-output`; `None` derives `<target>.swf`).
    #[flex(
        compat = "output",
        gnu = "output",
        short = 'o',
        value_name = "filename"
    )]
    pub output: Option<String>,

    /// Target player version (Java `-target-player`).
    #[flex(compat = "target-player", value_name = "version")]
    pub target_player: Option<String>,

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

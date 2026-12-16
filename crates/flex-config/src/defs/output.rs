//! Output/target groups (shared definition): `-output` (short
//! `-o`) and `-target-player` are identical single-value variables
//! in both tools (`Configuration.getOutputInfo` /
//! `getTargetPlayerInfo`, both single-set; `CompcConfiguration`
//! overrides only `output`'s required-ness, checked by callers).
//! They are two groups, not one, because consumers legitimately
//! separate them: the modern `flex` subcommands `check` and
//! `dump-config` take `--target-player` without an SWF `--output`
//! (FLEX-160), while `mxmlc`/`compc` compose both. `-link-report`
//! stays per-consumer: `mxmlc`'s `Option<PathBuf>` rejects an
//! empty `--link-report=` value while `compc`'s `Option<String>`
//! accepts it (slice-3a probe evidence).

use flex_config_derive::FlexConfig;

/// Output-file flag shared by both CLIs.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct OutputFile {
    /// Output file (Java `-output`; `mxmlc` derives `<target>.swf`
    /// when absent, `compc` requires it — checked by the caller).
    #[flex(
        compat = "output",
        gnu = "output",
        short = 'o',
        value_name = "filename"
    )]
    pub output: Option<String>,
}

/// Target-player version flag shared by both CLIs.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct TargetPlayer {
    /// Target player version (Java `-target-player`).
    #[flex(compat = "target-player", value_name = "version")]
    pub target_player: Option<String>,
}

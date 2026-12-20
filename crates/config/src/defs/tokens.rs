//! Invocation-token group (shared `mxmlc`/`compc` definition):
//! `-flexlib` / `-configname` are identical single-value tokens
//! in both tools (Java buffer tokens, `TokenContext` in
//! `flex-config`; the launcher `+flexlib=` token normalizes to
//! the same flag in both drivers).

use flex_config_derive::FlexConfig;

/// Flexlib/configname tokens shared by both CLIs.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct InvocationTokens {
    /// Flex framework directory (`application.home/frameworks`,
    /// else `FLEX_HOME`, else `"."`). Env layer: `$FLEX_HOME` gains
    /// the `frameworks` segment (`env_suffix`); the launcher's
    /// `+flexlib=` token normalizes to this flag (see `normalize`).
    #[flex(
        compat = "flexlib",
        value_name = "path",
        env = "FLEX_HOME",
        env_suffix = "/frameworks"
    )]
    pub flexlib: Option<String>,

    /// Config name (default `flex`) for the default config path.
    #[flex(compat = "configname", value_name = "name")]
    pub configname: Option<String>,
}

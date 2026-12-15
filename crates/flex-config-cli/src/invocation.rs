//! Invocation group: version/help triggers, config-file selection and
//! the `flexlib`/`configname` tokens (defined once via
//! `#[derive(FlexConfig)]`; see `docs/workflow/config-crate.md`).

use flex_config_derive::FlexConfig;

/// Invocation-level flags (version/help, `-load-config`, `-project`,
/// `-flexlib`, `-configname`).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Invocation {
    /// Print version and build stamp and exit
    /// (Java: `VersionInfo.buildMessage`, intercepted before validation).
    #[flex(compat = "version")]
    pub version: bool,

    /// Help keywords (Java `-help [keyword] [...]`, intercepted after CLI
    /// parse like `Mxmlc.processHelp`).
    #[flex(compat = "help", value_name = "keyword", num_args = "0..")]
    pub help: Vec<String>,

    /// Config file(s) over defaults (repeatable `-load-config`);
    /// defaults to `${flexlib}/${configname}-config.xml` when absent.
    #[flex(compat = "load-config", value_name = "filename")]
    pub load_config: Vec<String>,

    /// Whether any `-load-config+=` append was used (post-parse);
    /// when true the default config loads first (Java append semantics).
    /// Invocation state, not a config value: no clap arg, no TOML key.
    #[flex(skip)]
    pub load_config_append: bool,

    /// Project file (`flex.toml`); CLI flags beat it, it beats
    /// `flex-config.xml` defaults (no Java counterpart).
    #[flex(compat = "project", value_name = "filename")]
    pub project: Option<String>,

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

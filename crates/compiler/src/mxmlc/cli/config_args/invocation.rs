//! Invocation group (`mxmlc`-only remainder, defined once via
//! `#[derive(FlexConfig)]`): version/help triggers, config-file
//! selection and the port-only `-project` flag. The `flexlib`/
//! `configname` tokens are shared with `compc` and live in
//! `flex_config::defs::InvocationTokens` (slice 3a); the shapes
//! here diverge from `compc`'s (version is a `SetTrue` flag and
//! help is a keyword list in `mxmlc`, both optional-value bools
//! in `compc`; `-load-config` takes a required value here and an
//! optional one there), so they stay per-consumer.

use flex_config_derive::FlexConfig;

/// Invocation-level flags (version/help, `-load-config`, `-project`).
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

    /// Project file (`ashworks.toml`); CLI flags beat it, it beats
    /// `flex-config.xml` defaults (no Java counterpart).
    #[flex(compat = "project", value_name = "filename")]
    pub project: Option<String>,

    /// Convert `flex-config.xml` file(s) to `ashworks.toml` and exit
    /// (port-only; repeatable, layered in order like `-load-config`
    /// files). `--output` names the TOML destination (stdout when
    /// absent); see `cli::project::convert`.
    #[flex(compat = "convert-config", value_name = "filename")]
    pub convert_config: Vec<String>,

    /// Target main source for the converted `[[target]]` (port-only;
    /// `--convert-config` mode only). Without it, a single XML
    /// `file-specs` entry supplies the main, else no target is emitted.
    #[flex(compat = "convert-main", value_name = "filename")]
    pub convert_main: Option<String>,

    /// Target kind for the converted `[[target]]` (`application` or
    /// `library`; port-only, `--convert-config` mode only).
    #[flex(compat = "convert-kind", value_name = "kind")]
    pub convert_kind: Option<String>,
}

//! `compc` invocation triggers (defined once via
//! `#[derive(FlexConfig)]`): `-version`/`-help` are optional-value
//! bools here (Java `CompcConfiguration.getHelpInfo` is a greedy
//! keyword trigger intercepted upstream; the covered Rust subset
//! reads `=false` as off), unlike `mxmlc`'s `SetTrue` version and
//! keyword-list help, and `-load-config` takes an optional value
//! here (`-load-config` bare accepts) where `mxmlc` requires one.
//! The flexlib/configname tokens are shared (`flex_config::defs`).

use flex_config_derive::FlexConfig;

/// Version/help triggers and config-file selection.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Invocation {
    /// Print version and exit (Java `-version` trigger).
    #[flex(compat = "version", value_name = "bool")]
    pub version: Option<bool>,

    /// Print the start message and exit (Java `-help` trigger).
    #[flex(compat = "help", value_name = "bool")]
    pub help: Option<bool>,

    /// Config file(s) to layer over defaults (Java `-load-config`).
    #[flex(compat = "load-config", value_name = "filename", num_args = "0..=1")]
    pub load_config: Vec<String>,
}

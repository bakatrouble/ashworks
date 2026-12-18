//! Stage-4 ABC-optimizer opt-in flags (`-optimizer.*`), defined once
//! via `#[derive(FlexConfig)]`. Deliberately separate from the
//! historic `-optimize` flag (see `mxmlc-cli` `optimizer_flags`).

use flex_config_derive::FlexConfig;

/// Explicit ABC-optimizer flags.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Optimizer {
    /// Run the stage 3+ ABC passes on the merged PostLink ABCs
    /// (explicit opt-in; default off).
    #[flex(compat = "optimizer.optimize", value_name = "bool")]
    pub optimizer_optimize: Option<bool>,

    /// Passes to run, comma-separated stable names; repeatable.
    /// Naming passes implies `-optimizer.optimize`.
    #[flex(compat = "optimizer.passes", value_name = "pass,...")]
    pub optimizer_passes: Vec<String>,
}

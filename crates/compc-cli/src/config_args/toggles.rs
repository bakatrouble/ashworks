//! `compc` toggles (defined once via `#[derive(FlexConfig)]`).
//! `-debug` is ONE field with the `compiler.debug` alias (dual
//! spellings reject as a single-set error; `mxmlc` uses separate
//! fields and accepts them, short spelling wins) and
//! `-strict`/`-benchmark`/`-verbose-stacktraces` are
//! accepted-and-ignored optional strings (`num_args = "0..=1"`,
//! any value, bare accepts; `mxmlc` reads `strict`/`benchmark`
//! as Java bools) — both shapes stay per-consumer.

use flex_config_derive::FlexConfig;

/// Compute-digest/debug toggles and accepted-unused switches.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Toggles {
    /// Compute catalog digests (Java `-compute-digest`, default on).
    #[flex(compat = "compute-digest", value_name = "bool")]
    pub compute_digest: Option<bool>,

    /// Debug SWCs (Java `-compiler.debug`).
    #[flex(compat = "debug", gnu = "compiler.debug", value_name = "bool")]
    pub debug: Option<bool>,

    /// Accepted, unused by the covered pipeline (Java `-benchmark`).
    #[flex(compat = "benchmark", value_name = "bool", num_args = "0..=1")]
    pub benchmark: Option<String>,

    /// Accepted, unused by the covered pipeline (Java `-compiler.strict`).
    #[flex(compat = "strict", value_name = "bool", num_args = "0..=1")]
    pub strict: Option<String>,

    /// Accepted, unused by the covered pipeline (Java `-verbose-stacktraces`).
    #[flex(
        compat = "verbose-stacktraces",
        value_name = "bool",
        num_args = "0..=1"
    )]
    pub verbose_stacktraces: Option<String>,

    /// Persistent per-unit cache directory (port-only
    /// `--incremental-cache-dir`; same spelling/semantics as
    /// `mxmlc-cli`, see `docs/workflow/incremental.md`). Absent
    /// disables the cache entirely.
    #[flex(compat = "incremental-cache-dir", value_name = "dir")]
    pub incremental_cache_dir: Option<String>,
}

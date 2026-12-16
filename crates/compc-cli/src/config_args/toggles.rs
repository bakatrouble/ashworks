//! `compc` toggles (defined once via `#[derive(FlexConfig)]`).
//! `-debug` is ONE field with the `compiler.debug` alias (dual
//! spellings reject as a single-set error; `mxmlc` uses separate
//! fields and accepts them, short spelling wins) and
//! `-strict`/`-benchmark`/`-verbose-stacktraces` are
//! accepted-and-ignored optional strings (`num_args = "0..=1"`,
//! any value, bare accepts; `mxmlc` reads `strict`/`benchmark`
//! as Java bools) — both shapes stay per-consumer. The port-only
//! `-jobs` worker count also lives here: compc has no `Compiler`
//! group, so this is the same driver-knob home as `mxmlc`'s
//! `config_args::compiler::Compiler::jobs` (see `crate::jobs_flag`).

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

    /// Omit trace statements (Java `-compiler.omit-trace-statements`,
    /// alias `-omit-trace-statements`; default true).
    #[flex(
        compat = "omit-trace-statements",
        gnu = "compiler.omit-trace-statements",
        value_name = "bool"
    )]
    pub omit_trace_statements: Option<bool>,

    /// Parallel worker count (port-only `-jobs[=<n>]`, `-j[=<n>]`;
    /// see `docs/workflow/parallelize.md`). Absent = 1 (serial
    /// baseline); bare flag = available parallelism (the `auto`
    /// sentinel). A compiler-driver knob, hence this group — the
    /// same placement as `mxmlc`'s `Compiler::jobs`. Java `compc`
    /// has no `jobs` variable.
    #[flex(
        compat = "jobs",
        short = 'j',
        value_name = "n",
        num_args = "0..=1",
        default_missing = "auto"
    )]
    pub jobs: Option<String>,

    /// Accepted, unused by the covered pipeline (Java `-benchmark`).
    #[flex(compat = "benchmark", value_name = "bool", num_args = "0..=1")]
    pub benchmark: Option<String>,

    /// Accepted, unused by the covered pipeline (Java `-compiler.strict`).
    #[flex(compat = "strict", value_name = "bool", num_args = "0..=1")]
    pub strict: Option<String>,

    /// Allow overlapping source-path entries (Java
    /// `-compiler.allow-source-path-overlap`).
    #[flex(compat = "compiler.allow-source-path-overlap", value_name = "bool")]
    pub allow_source_path_overlap: Option<bool>,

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

    /// Watch mode (port-only `--watch`; same spelling/semantics as
    /// `mxmlc-cli`, see `docs/workflow/incremental.md` "Watch
    /// mode"). Absent/`false` is a normal one-shot compile.
    #[flex(compat = "watch", value_name = "bool")]
    pub watch: Option<bool>,
}

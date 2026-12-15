//! Modern (`flex`) command-line surface: clap subcommands over the
//! shared `mxmlc-cli` pipeline. This module only declares flags; the
//! translation to the `mxmlc` argv lives in [`super::translate`].
//!
//! The covered subset mirrors the flags the existing `mxmlc` `Args`
//! already supports for the common cases. Everything else is a clap
//! error at this layer (exit 2) rather than a silent drop: see
//! `docs/workflow/modern-cli.md` for the gap list.

use clap::{Args as ClapArgs, Parser, Subcommand};

/// Top-level `flex` command: `build` and `check` subcommands.
#[derive(Debug, Parser)]
#[command(
    name = "flex",
    version,
    about = "Apache Flex modern CLI (build/check over the mxmlc pipeline)",
    long_about = "Modern Apache Flex command line. Compilation itself is delegated to the mxmlc pipeline (mxmlc-cli), so diagnostics, exit codes and SWF output match an equivalent mxmlc invocation.",
    subcommand_required = true,
    arg_required_else_help = true
)]
pub struct Cli {
    /// Subcommand to run.
    #[command(subcommand)]
    pub command: Command,
}

/// `flex` subcommands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Compile target(s) to SWF(s) (the `mxmlc` compile path).
    Build(BuildArgs),
    /// Run the full diagnostic pipeline without writing outputs
    /// (the `mxmlc --check` path).
    Check(CheckArgs),
}

/// Flags shared by `build` and `check` (everything except the
/// build-only `--output`; `check` takes no `--output` because it
/// never writes an output file).
#[derive(Debug, Default, ClapArgs)]
pub struct CommonArgs {
    /// Flex framework directory (the `mxmlc` `--flexlib`).
    #[arg(long = "flexlib", value_name = "path")]
    pub flexlib: Option<String>,

    /// Config name (default `flex`) for the default config path.
    #[arg(long = "configname", value_name = "name")]
    pub configname: Option<String>,

    /// Config file over defaults (repeatable). Naming a config this
    /// way replaces the default `${flexlib}/${configname}-config.xml`,
    /// exactly like `mxmlc --load-config`.
    #[arg(long = "load-config", value_name = "filename")]
    pub load_config: Vec<String>,

    /// Project file (`flex.toml`); delegated to `mxmlc --project`, so
    /// project discovery and precedence are the pipeline's own.
    #[arg(long = "project", value_name = "filename")]
    pub project: Option<String>,

    /// Source-path root (repeatable, comma-separated values are
    /// split by the pipeline as for `mxmlc --source-path`).
    #[arg(long = "source-path", value_name = "path")]
    pub source_path: Vec<String>,

    /// Extra SWC library path (repeatable). Translated to the
    /// pipeline's `--compiler.library-path`.
    #[arg(long = "library-path", value_name = "path")]
    pub library_path: Vec<String>,

    /// Target player version (e.g. `27.0`).
    #[arg(long = "target-player", value_name = "version")]
    pub target_player: Option<String>,

    /// Generate debuggable SWFs (`--debug[=true|false]`).
    #[arg(
        long = "debug",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub debug: Option<bool>,

    /// Enable post-link SWF optimization (`--optimize[=true|false]`).
    #[arg(
        long = "optimize",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub optimize: Option<bool>,

    /// AS3 strict error checking (`--strict[=true|false]`).
    #[arg(
        long = "strict",
        value_name = "bool",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true"
    )]
    pub strict: Option<bool>,

    /// Diagnostics format: `text` (default), `json` or `sarif`.
    /// Structured formats are rendered by the shared pipeline, so
    /// records and exit codes are identical to `mxmlc`.
    #[arg(
        long = "diagnostics-format",
        value_name = "format",
        value_parser = clap::builder::PossibleValuesParser::new(["text", "json", "sarif"])
    )]
    pub diagnostics_format: Option<String>,

    /// Structured diagnostics file (default stdout; json/sarif only).
    #[arg(long = "diagnostics-output", value_name = "filename")]
    pub diagnostics_output: Option<String>,

    /// Multi-target spec `<source>[=<output>]` (repeatable), passed
    /// through to the pipeline's multi-target mode. Do not combine
    /// with positional targets; the pipeline rejects that mix.
    #[arg(long = "target", value_name = "source[=output]")]
    pub target: Vec<String>,
}

/// `flex build` arguments.
#[derive(Debug, ClapArgs)]
pub struct BuildArgs {
    /// Shared build/check flags.
    #[command(flatten)]
    pub common: CommonArgs,

    /// Output file. With multiple `--target` specs each spec names
    /// its own output instead (see `--target`).
    #[arg(short = 'o', long = "output", value_name = "filename")]
    pub output: Option<String>,

    /// Source file to compile. Exactly one in single-file mode (the
    /// pipeline's own rule); use repeated `--target` specs to build
    /// several targets in one invocation.
    #[arg(value_name = "TARGET")]
    pub targets: Vec<String>,
}

/// `flex check` arguments.
#[derive(Debug, ClapArgs)]
pub struct CheckArgs {
    /// Shared build/check flags.
    #[command(flatten)]
    pub common: CommonArgs,

    /// Source file to check. Exactly one in single-file mode; use
    /// repeated `--target` specs to check several targets.
    #[arg(value_name = "TARGET")]
    pub targets: Vec<String>,
}

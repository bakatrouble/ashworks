//! Top-level unified `mxmlc` argument struct (defined in
//! `mxmlc-cli`, its consumer): the config groups flattened
//! into one clap `Parser` (plus the file-spec positional);
//! slice 3a splits the shared groups (tokens/output-core/
//! diagnostics) into `flex_config::defs`, consumed here. It
//! mirrors the former hand-written `Args` field-for-field
//! (including separate dotted/prefix-less spellings) so parse
//! behavior is unchanged; the `*_value` resolved accessors on the
//! groups perform the merges `cli_overrides` does. Collapsing
//! alias pairs into single fields is a later migration (see
//! `docs/workflow/config-crate.md`).

use clap::{CommandFactory, Parser};
use serde::{Deserialize, Serialize};

/// `mxmlc` command-line surface (unified definition, FLEX-152).
/// Help names, usage and disabled built-ins mirror `mxmlc-cli`'s `Args`;
/// single-dash Java spellings are accepted via
/// [`flex_config::normalize::normalize_java_flags`] in [`parse_compat`].
#[derive(Debug, Default, Clone, PartialEq, Eq, Parser, Serialize, Deserialize)]
#[command(
    name = "mxmlc-cli",
    about = "Apache Flex mxmlc port (Rust: config resolution + single-file compile pipeline)",
    override_usage = "mxmlc-cli [OPTIONS] [--] <file-spec>",
    disable_version_flag = true,
    disable_help_flag = true,
    arg_required_else_help = false
)]
pub struct MxmlcArgs {
    /// Invocation flags (version/help/load-config/project).
    #[command(flatten)]
    #[serde(flatten)]
    pub invocation: super::invocation::Invocation,

    /// Shared flexlib/configname tokens (`flex_config::defs`).
    #[command(flatten)]
    #[serde(flatten)]
    pub tokens: flex_config::defs::InvocationTokens,

    /// Shared output-file flag (`flex_config::defs`).
    #[command(flatten)]
    #[serde(flatten)]
    pub output: flex_config::defs::OutputFile,

    /// Shared target-player flag (`flex_config::defs`).
    #[command(flatten)]
    #[serde(flatten)]
    pub target_player: flex_config::defs::TargetPlayer,

    /// `mxmlc`-only output flags (swf-version/dump-config/target).
    #[command(flatten)]
    #[serde(flatten)]
    pub output_extras: super::output::OutputExtras,

    /// Shared structured-diagnostics flags (`flex_config::defs`).
    #[command(flatten)]
    #[serde(flatten)]
    pub diagnostics: flex_config::defs::Diagnostics,

    /// Port-only check mode and diagnostics-output file.
    #[command(flatten)]
    #[serde(flatten)]
    pub diagnostics_extras: super::diagnostics::DiagnosticsExtras,

    /// Source/library paths and locales.
    #[command(flatten)]
    #[serde(flatten)]
    pub paths: super::paths::Paths,

    /// Compiler toggles, warnings and defines.
    #[command(flatten)]
    #[serde(flatten)]
    pub compiler: super::compiler::Compiler,

    /// Movie defaults (`-use-network`, `-default-*`).
    #[command(flatten)]
    #[serde(flatten)]
    pub defaults: super::defaults::MovieDefaults,

    /// SWC inclusion and RSL flags.
    #[command(flatten)]
    #[serde(flatten)]
    pub swc_rsl: super::swc_rsl::SwcRsl,

    /// Accepted dotted extras (fonts/metadata/projector/...).
    #[command(flatten)]
    #[serde(flatten)]
    pub dotted: super::dotted::DottedExtras,

    /// Stage-4 ABC-optimizer opt-in flags.
    #[command(flatten)]
    #[serde(flatten)]
    pub optimizer: super::optimizer::Optimizer,

    /// Target file(s) to compile (positionals after `--` too).
    #[arg(value_name = "file-spec")]
    #[serde(rename = "file-spec", default)]
    pub file_specs: Vec<String>,
}

impl MxmlcArgs {
    /// The compat clap `Command` generated from this definition
    /// (single-dash Java longs are fed through
    /// [`flex_config::normalize::normalize_java_flags`] before parsing; see
    /// [`parse_compat`]).
    #[must_use]
    pub fn compat_command() -> clap::Command {
        Self::command()
    }

    /// Parse raw Java-style argv (without the program name): normalize
    /// single-dash longs, then clap-parse into the unified struct.
    /// `-load-config+=` append detection mirrors the `mxmlc-cli`
    /// driver probe. The `AmbiguousParse` list-var check is the
    /// caller's pre-parse step, as in `mxmlc-cli` (see
    /// [`flex_config::normalize::ambiguous_list_var`]).
    pub fn parse_compat(raw: &[String]) -> Result<Self, clap::Error> {
        let append = raw.iter().any(|a| a.contains("load-config+="));
        let normalized = flex_config::normalize::normalize_java_flags(raw);
        Self::try_parse_from(std::iter::once("mxmlc-cli".to_string()).chain(normalized)).map(
            |mut parsed| {
                parsed.invocation.load_config_append = append;
                parsed
            },
        )
    }

    /// Whether any raw `-load-config+=` append was seen (post-parse).
    #[must_use]
    pub fn load_config_append(&self) -> bool {
        self.invocation.load_config_append
    }

    /// Effective `--check` mode (`--check=false` is a normal compile).
    #[must_use]
    pub fn is_check_mode(&self) -> bool {
        self.diagnostics_extras.is_check_mode()
    }

    /// Effective `--watch` mode (`--watch=false` is a normal compile).
    #[must_use]
    pub fn is_watch_mode(&self) -> bool {
        self.diagnostics_extras.is_watch_mode()
    }
}

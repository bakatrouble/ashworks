//! `compc` setting definitions (FLEX-152 slice 3a): derive-based
//! config groups flattened into [`ClapArgs`], composing the shared
//! `flex_config::defs` groups (invocation tokens, output core,
//! structured diagnostics — fields identical in both CLIs) with
//! `compc`-only groups defined here on `#[derive(FlexConfig)]`.
//! The former hand-written clap `Args` mirror (`clap_args.rs`) is
//! deleted; conversion to the public `CompcArgs` shape and the
//! reference-shaped error mapping stay in `crate::compc::args`.

pub mod diagnostics;
pub mod include;
pub mod invocation;
pub mod output;
pub mod paths;
pub mod toggles;

use clap::Parser;

use crate::compc::args::{CompcArgs, push_list};

/// `compc` command-line surface (covered subset), composed from the
/// shared `flex_config::defs` groups plus the `compc`-only groups.
/// Disabled built-in help/version: `-help`/`-version` are reference
/// triggers handled by the caller, not clap actions.
#[derive(Debug, Parser)]
#[expect(
    dead_code,
    reason = "strict/verbose-stacktraces/file_specs are accepted-and-ignored covered-set inputs"
)]
#[command(
    name = "compc-cli",
    disable_version_flag = true,
    disable_help_flag = true,
    arg_required_else_help = false
)]
pub(crate) struct ClapArgs {
    /// Shared flexlib/configname tokens (`flex_config::defs`).
    #[command(flatten)]
    pub tokens: flex_config::defs::InvocationTokens,

    /// Shared output-file flag (`flex_config::defs`).
    #[command(flatten)]
    pub output: flex_config::defs::OutputFile,

    /// Shared target-player flag (`flex_config::defs`).
    #[command(flatten)]
    pub target_player: flex_config::defs::TargetPlayer,

    /// Shared structured-diagnostics flags (`flex_config::defs`).
    #[command(flatten)]
    pub diagnostics: flex_config::defs::Diagnostics,

    /// `compc`-only diagnostics-output remainder.
    #[command(flatten)]
    pub diagnostics_remainder: diagnostics::DiagnosticsRemainder,

    /// `compc`-only invocation triggers (version/help/load-config).
    #[command(flatten)]
    pub invocation: invocation::Invocation,

    /// `compc`-only include-* roots.
    #[command(flatten)]
    pub include: include::Include,

    /// `compc` library/source paths and locales (alias-pair shapes).
    #[command(flatten)]
    pub paths: paths::LibraryPaths,

    /// `compc`-only toggles (compute-digest/debug/strict/...).
    #[command(flatten)]
    pub toggles: toggles::Toggles,

    /// `compc`-only output remainder (directory/size-report).
    #[command(flatten)]
    pub output_remainder: output::OutputRemainder,

    /// Bare tokens: the pre-clap parser ignored them (compc has no
    /// file-spec argument); captured here so clap does not reject them.
    #[arg(value_name = "file-spec")]
    pub file_specs: Vec<String>,
}

fn expanded(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        push_list(&mut out, value);
    }
    out
}

impl ClapArgs {
    /// Convert the grouped definition into the public [`CompcArgs`]
    /// shape: comma-list variables expand, pair/raw variables stay
    /// verbatim.
    pub(crate) fn into_compc(self) -> CompcArgs {
        CompcArgs {
            output: self.output.output,
            directory: self.output_remainder.directory.unwrap_or(false),
            include_classes: expanded(&self.include.classes),
            include_sources: expanded(&self.include.sources),
            include_namespaces: expanded(&self.include.namespace_uris),
            include_resource_bundles: expanded(&self.include.resource_bundles),
            include_files: self.include.files,
            include_libraries: expanded(&self.paths.include_libraries),
            external_library_path: expanded(&self.paths.external_library_path),
            library_path: expanded(&self.paths.library_path),
            namespaces: self.paths.namespaces,
            source_path: expanded(&self.paths.source_path),
            link_report: self.output_remainder.link_report,
            size_report: self.output_remainder.size_report,
            target_player: self.target_player.target_player,
            locale: expanded(&self.paths.locale),
            locale_scan: Vec::new(),
            keep_as3_metadata: expanded(&self.paths.keep_as3_metadata),
            compute_digest: self.toggles.compute_digest,
            debug: self.toggles.debug,
            omit_trace_statements: self.toggles.omit_trace_statements,
            allow_source_path_overlap: self.toggles.allow_source_path_overlap,
            jobs: self.toggles.jobs,
            benchmark: self.toggles.benchmark,
            benchmark_compiler_details: self.toggles.benchmark_compiler_details,
            flexlib: self.tokens.flexlib,
            configname: self.tokens.configname,
            load_config: self.invocation.load_config,
            diagnostics_format: self.diagnostics.diagnostics_format,
            diagnostics_output: self.diagnostics_remainder.diagnostics_output,
            incremental_cache_dir: self.toggles.incremental_cache_dir,
            watch: self.toggles.watch,
            check: self.diagnostics_remainder.check,
            version: self.invocation.version.unwrap_or(false),
            help: self.invocation.help.unwrap_or(false),
        }
    }
}

//! `clap` derive surface for `compc`: single-dash Java spellings are
//! rewritten first ([`normalize_java_flags`], as in `mxmlc-cli`), then
//! parsed into [`ClapArgs`]; the caller maps failures back to the
//! reference-shaped error line.

use clap::Parser;

use crate::args::{CompcArgs, push_list};

/// Long flags the Java launcher spells with one dash. Clap wants two
/// dashes, so single-dash spellings are rewritten before parsing;
/// unknown `-x` spellings still fail as clap errors (mapped below).
const JAVA_LONG_FLAGS: &[&str] = &[
    "version",
    "help",
    "load-config",
    "flexlib",
    "configname",
    "output",
    "directory",
    "include-classes",
    "include-sources",
    "include-namespaces",
    "include-resource-bundles",
    "include-file",
    "include-libraries",
    "compiler.include-libraries",
    "compiler.external-library-path",
    "external-library-path",
    "compiler.library-path",
    "library-path",
    "compiler.namespaces.namespace",
    "namespace",
    "source-path",
    "compiler.source-path",
    "link-report",
    "size-report",
    "diagnostics-format",
    "diagnostics-output",
    "target-player",
    "locale",
    "compiler.locale",
    "keep-as3-metadata",
    "compiler.keep-as3-metadata",
    "compute-digest",
    "debug",
    "compiler.debug",
    "benchmark",
    "strict",
    "verbose-stacktraces",
];

pub(crate) fn normalize_java_flags(args: &[String]) -> Vec<String> {
    args.iter()
        .map(|arg| {
            // `+flexlib` / `+configname` tokens (Java `+token` spellings,
            // `CommandLineConfigurator.java:104-137`): scalar tokens, so
            // `+flexlib path` resolves exactly like `--flexlib path`.
            for token in ["flexlib", "configname"] {
                if let Some(rest) = arg.strip_prefix('+').and_then(|r| r.strip_prefix(token))
                    && (rest.is_empty() || rest.starts_with('='))
                {
                    return format!("--{token}{rest}");
                }
            }
            if let Some(rest) = arg.strip_prefix('-')
                && !rest.starts_with('-')
            {
                // `+=` is Java's append spelling: `--flag+=v` would hand
                // clap the value `+=v`, so rewrite to `--flag=v` and
                // match the base name (trailing `+`) against the table.
                let (name_part, value_part) = match rest.find('=') {
                    Some(eq) => (&rest[..eq], Some(&rest[eq + 1..])),
                    None => (rest, None),
                };
                let base = name_part.strip_suffix('+').unwrap_or(name_part);
                // Dotted names (`compiler.debug`) are always long flags;
                // single-char alphas are shorts (`-o`).
                let is_long = base.contains('.')
                    || base.contains('-')
                    || JAVA_LONG_FLAGS.contains(&base)
                    || base.len() > 1;
                if is_long {
                    return match value_part {
                        Some(value) => {
                            let value = value.strip_prefix('+').unwrap_or(value);
                            format!("--{base}={value}")
                        }
                        None => format!("--{base}"),
                    };
                }
                // Short `-o+=v` append: strip the `+`s so clap sees `-o=v`.
                if let Some(value) = value_part
                    && name_part.ends_with('+')
                {
                    let value = value.strip_prefix('+').unwrap_or(value);
                    return format!("-{base}={value}");
                }
            }
            arg.clone()
        })
        .collect()
}

/// `compc` command-line surface (covered subset), clap derive mirror of
/// [`CompcArgs`]. Disabled built-in help/version: `-help`/`-version` are
/// reference triggers handled by the caller, not clap actions.
#[derive(Debug, Parser)]
#[allow(
    dead_code,
    reason = "benchmark/strict/verbose-stacktraces/file_specs are accepted-and-ignored covered-set inputs"
)]
#[command(
    name = "compc-cli",
    disable_version_flag = true,
    disable_help_flag = true,
    arg_required_else_help = false
)]
pub(crate) struct ClapArgs {
    /// Output SWC (Java `-output`; required, checked by caller).
    #[arg(short = 'o', long = "output", value_name = "filename")]
    output: Option<String>,

    /// Write an SWC directory instead of an archive (Java `-directory`).
    #[arg(long = "directory", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    directory: Option<bool>,

    /// Classes to include (Java `-include-classes`, alias `-ic`).
    #[arg(long = "include-classes", alias = "ic", value_name = "class", num_args = 0..=1)]
    include_classes: Vec<String>,

    /// Source directories (Java `-include-sources`, alias `-is`).
    #[arg(long = "include-sources", alias = "is", value_name = "path", num_args = 0..=1)]
    include_sources: Vec<String>,

    /// Namespace URIs to include (Java `-include-namespaces`, alias `-in`).
    #[arg(long = "include-namespaces", alias = "in", value_name = "uri", num_args = 0..=1)]
    include_namespaces: Vec<String>,

    /// Resource bundles to include (Java `-include-resource-bundles`, alias `-ir`).
    #[arg(long = "include-resource-bundles", alias = "ir", value_name = "bundle", num_args = 0..=1)]
    include_resource_bundles: Vec<String>,

    /// Extra files to embed (`name,path` pairs; Java `-include-file`, alias `-if`).
    #[arg(long = "include-file", alias = "if", value_name = "name,path", num_args = 0..=1)]
    include_files: Vec<String>,

    /// SWCs forced into the output (Java `-compiler.include-libraries`).
    #[arg(long = "compiler.include-libraries", alias = "include-libraries", value_name = "library", num_args = 0..=1)]
    include_libraries: Vec<String>,

    /// Extern SWCs (Java `-compiler.external-library-path`).
    #[arg(long = "compiler.external-library-path", alias = "external-library-path", value_name = "swc-or-dir", num_args = 0..=1)]
    external_library_path: Vec<String>,

    /// Library paths (Java `-compiler.library-path`).
    #[arg(long = "compiler.library-path", alias = "library-path", value_name = "swc-or-dir", num_args = 0..=1)]
    library_path: Vec<String>,

    /// Namespace mappings (`uri,manifest`; Java `-compiler.namespaces.namespace`).
    #[arg(long = "compiler.namespaces.namespace", alias = "namespace", value_name = "uri,manifest", num_args = 0..=1)]
    namespaces: Vec<String>,

    /// Source-path roots (Java `-compiler.source-path`).
    #[arg(long = "compiler.source-path", alias = "source-path", value_name = "path", num_args = 0..=1)]
    source_path: Vec<String>,

    /// Link report destination (Java `-link-report`).
    #[arg(long = "link-report", value_name = "filename")]
    link_report: Option<String>,

    /// Size report destination (Java `-size-report`).
    #[arg(long = "size-report", value_name = "filename")]
    size_report: Option<String>,

    /// Diagnostics format: `text` (default), `json` or `sarif`
    /// (Rust-port extension shared with `mxmlc`).
    #[arg(
        long = "diagnostics-format",
        value_name = "format",
        value_parser = clap::builder::PossibleValuesParser::new(["text", "json", "sarif"])
    )]
    diagnostics_format: Option<String>,

    /// Structured diagnostics destination file (default stdout).
    #[arg(long = "diagnostics-output", value_name = "filename")]
    diagnostics_output: Option<String>,

    /// Target player version (Java `-target-player`).
    #[arg(long = "target-player", value_name = "version")]
    target_player: Option<String>,

    /// Locales (Java `-compiler.locale`).
    #[arg(long = "compiler.locale", alias = "locale", value_name = "locale", num_args = 0..=1)]
    locale: Vec<String>,

    /// Metadata to keep (Java `-compiler.keep-as3-metadata`).
    #[arg(long = "compiler.keep-as3-metadata", alias = "keep-as3-metadata", value_name = "name", num_args = 0..=1)]
    keep_as3_metadata: Vec<String>,

    /// Compute catalog digests (Java `-compute-digest`, default on).
    #[arg(long = "compute-digest", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    compute_digest: Option<bool>,

    /// Debug SWCs (Java `-compiler.debug`).
    #[arg(long = "debug", alias = "compiler.debug", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    debug: Option<bool>,

    /// Flex framework directory (`${flexlib}` token).
    #[arg(long = "flexlib", value_name = "path")]
    flexlib: Option<String>,

    /// Config name for the default config path.
    #[arg(long = "configname", value_name = "name")]
    configname: Option<String>,

    /// Config file(s) to layer over defaults (Java `-load-config`).
    #[arg(long = "load-config", value_name = "filename", num_args = 0..=1)]
    load_config: Vec<String>,

    /// Print version and exit (Java `-version` trigger).
    #[arg(long = "version", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    version: Option<bool>,

    /// Print the start message and exit (Java `-help` trigger).
    #[arg(long = "help", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    help: Option<bool>,

    /// Accepted, unused by the covered pipeline (Java `-benchmark`).
    #[arg(long = "benchmark", value_name = "bool", num_args = 0..=1)]
    benchmark: Option<String>,

    /// Accepted, unused by the covered pipeline (Java `-compiler.strict`).
    #[arg(long = "strict", value_name = "bool", num_args = 0..=1)]
    strict: Option<String>,

    /// Accepted, unused by the covered pipeline (Java `-verbose-stacktraces`).
    #[arg(long = "verbose-stacktraces", value_name = "bool", num_args = 0..=1)]
    verbose_stacktraces: Option<String>,

    /// Bare tokens: the pre-clap parser ignored them (compc has no
    /// file-spec argument); captured here so clap does not reject them.
    #[arg(value_name = "file-spec")]
    file_specs: Vec<String>,
}

fn expanded(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for value in values {
        push_list(&mut out, value);
    }
    out
}

impl ClapArgs {
    /// Convert the clap mirror into the public [`CompcArgs`] shape:
    /// comma-list variables expand, pair/raw variables stay verbatim.
    pub(crate) fn into_compc(self) -> CompcArgs {
        CompcArgs {
            output: self.output,
            directory: self.directory.unwrap_or(false),
            include_classes: expanded(&self.include_classes),
            include_sources: expanded(&self.include_sources),
            include_namespaces: expanded(&self.include_namespaces),
            include_resource_bundles: expanded(&self.include_resource_bundles),
            include_files: self.include_files,
            include_libraries: expanded(&self.include_libraries),
            external_library_path: expanded(&self.external_library_path),
            library_path: expanded(&self.library_path),
            namespaces: self.namespaces,
            source_path: expanded(&self.source_path),
            link_report: self.link_report,
            size_report: self.size_report,
            target_player: self.target_player,
            locale: expanded(&self.locale),
            keep_as3_metadata: expanded(&self.keep_as3_metadata),
            compute_digest: self.compute_digest,
            debug: self.debug,
            flexlib: self.flexlib,
            configname: self.configname,
            load_config: self.load_config,
            diagnostics_format: self.diagnostics_format,
            diagnostics_output: self.diagnostics_output,
            version: self.version.unwrap_or(false),
            help: self.help.unwrap_or(false),
        }
    }
}

use std::path::PathBuf;

use clap::Parser;

/// Long flags the Java launcher spells with one dash (`-output`, `-dump-config`,
/// …). Clap wants two dashes, so single-dash spellings are rewritten before
/// parsing; unknown `-x` spellings still fail as clap errors (exit 2).
const JAVA_LONG_FLAGS: &[&str] = &[
    "version",
    "help",
    "load-config",
    "project",
    "flexlib",
    "configname",
    "output",
    "target-player",
    "swf-version",
    "dump-config",
    "link-report",
    "diagnostics-format",
    "diagnostics-output",
    "debug",
    "optimize",
    "strict",
    "accessible",
    "source-path",
    "locale",
    "theme",
    "namespace",
    "runtime-shared-library-path",
    "runtime-shared-libraries",
    "static-link-runtime-shared-libraries",
    "remove-unused-rsls",
    "use-network",
    "default-size",
    "default-background-color",
    "default-script-limits",
    "default-frame-rate",
    "frames.frame",
    "benchmark",
    "externs",
    "includes",
    "include-inheritance-dependencies-only",
    "include-resource-bundles",
    "resource-bundle-list",
    "keep-generated-actionscript",
    "compiler.library-path",
    "compiler.external-library-path",
    "compiler.source-path",
    "compiler.services",
    "compiler.namespaces.namespace",
    "compiler.mxml.compatibility-version",
    "compiler.mobile",
    "compiler.keep-as3-metadata",
    "compiler.theme",
    "compiler.preloader",
];

pub(crate) fn normalize_java_flags(args: &[String]) -> Vec<String> {
    args.iter()
        .map(|arg| {
            // `+flexlib=…` (append-style flexlib token): scalar token, so it
            // resolves exactly like `--flexlib=…`; the append flag only
            // matters for list re-expansion, which the single-pass resolver
            // never does (file-pass paths expand once, CLI paths verbatim).
            if let Some(rest) = arg.strip_prefix("+flexlib")
                && (rest.is_empty() || rest.starts_with('='))
            {
                return format!("--flexlib{rest}");
            }
            if let Some(rest) = arg.strip_prefix("+configname")
                && (rest.is_empty() || rest.starts_with('='))
            {
                return format!("--configname{rest}");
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
                // single-char alphas are shorts (`-o`, `-l`).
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
                // Short `-l+=v` append: strip the `+`s so clap sees
                // `-l=v` (single-char shorts never need the append
                // marker; layering appends repeatables anyway).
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

/// List-valued config variables (`ConfigurationInfo` "infinite list");
/// space-separated spellings are rejected (`AmbiguousParse`).
const LIST_VARS: &[(&str, &str)] = &[
    ("locale", "compiler.locale"),
    ("compiler.locale", "compiler.locale"),
    ("source-path", "compiler.source-path"),
    ("compiler.source-path", "compiler.source-path"),
    ("library-path", "compiler.library-path"),
    ("compiler.library-path", "compiler.library-path"),
    ("external-library-path", "compiler.external-library-path"),
    (
        "compiler.external-library-path",
        "compiler.external-library-path",
    ),
    ("theme", "compiler.theme"),
    ("compiler.theme", "compiler.theme"),
    ("namespace", "compiler.namespaces.namespace"),
    (
        "compiler.namespaces.namespace",
        "compiler.namespaces.namespace",
    ),
    ("keep-as3-metadata", "compiler.keep-as3-metadata"),
    ("compiler.keep-as3-metadata", "compiler.keep-as3-metadata"),
    ("includes", "includes"),
    ("include-resource-bundles", "include-resource-bundles"),
    ("runtime-shared-library-path", "runtime-shared-library-path"),
];

/// Detect the `AmbiguousParse` case: list-valued option without `=`
/// followed by >1 token and no terminating option.
pub(crate) fn ambiguous_list_var(args: &[String]) -> Option<&'static str> {
    for (idx, arg) in args.iter().enumerate() {
        if arg == "--" {
            break;
        }
        let Some(name) = arg.strip_prefix("--") else {
            continue;
        };
        if name.contains('=') {
            continue;
        }
        let Some((_, canonical)) = LIST_VARS.iter().find(|(n, _)| *n == name) else {
            continue;
        };
        let first_value = idx + 1;
        if args.len().saturating_sub(first_value) <= 1 {
            continue;
        }
        // The reference scans from the second value onward; a later
        // option (or `--`) terminates the list and removes the ambiguity.
        if !args[first_value + 1..].iter().any(|a| a.starts_with('-')) {
            return Some(canonical);
        }
    }
    None
}

/// `mxmlc` command-line surface (covered subset). Help names mirror
/// the Java CLI; `--double-dash` spellings are accepted, and
/// single-dash longs are rewritten by [`normalize_java_flags`].
#[derive(Debug, Parser)]
#[command(
    name = "mxmlc-cli",
    about = "Apache Flex mxmlc port (Rust: config resolution + single-file compile pipeline)",
    override_usage = "mxmlc-cli [OPTIONS] [--] <file-spec>",
    disable_version_flag = true,
    disable_help_flag = true,
    arg_required_else_help = false
)]
pub(crate) struct Args {
    /// Print version and build stamp and exit
    /// (Java: `VersionInfo.buildMessage`, intercepted before validation).
    #[arg(long = "version")]
    pub(crate) version: bool,

    /// Help keywords (Java `-help [keyword] [...]`, intercepted after CLI
    /// parse like `Mxmlc.processHelp`).
    #[arg(long = "help", value_name = "keyword", num_args = 0..)]
    pub(crate) help: Vec<String>,

    /// Config file(s) to layer over defaults; repeatable like Java's
    /// `allowMultiple` `-load-config`. Defaults to
    /// `${flexlib}/${configname}-config.xml` when absent.
    #[arg(long = "load-config", value_name = "filename")]
    pub(crate) load_config: Vec<String>,

    /// Whether any `-load-config+=` append was used (set post-parse from raw
    /// argv; `normalize_java_flags` strips the `+`). When true, the default
    /// config loads first, mirroring Java append semantics.
    #[arg(skip)]
    pub(crate) load_config_append: bool,

    /// Project file (`flex.toml`) to compile (new surface; no Java
    /// counterpart). Without it, a `flex.toml` discovered in cwd/parents
    /// applies only when no file-spec was given. CLI flags beat the
    /// project file, which beats `flex-config.xml` defaults.
    #[arg(long = "project", value_name = "filename")]
    pub(crate) project: Option<String>,

    /// Flex framework directory for `${flexlib}` token expansion
    /// (Java: `application.home/frameworks`, else `"."`).
    /// Falls back to `FLEX_HOME`, then `"."`.
    #[arg(long = "flexlib", value_name = "path")]
    pub(crate) flexlib: Option<String>,

    /// Config name for the default config path
    /// (`${flexlib}/${configname}-config.xml`); default `flex`.
    #[arg(long = "configname", value_name = "name")]
    pub(crate) configname: Option<String>,

    /// Output file (Java `-output`; `None` derives `<target>.swf`).
    #[arg(short = 'o', long = "output", value_name = "filename")]
    pub(crate) output: Option<String>,

    /// Target player version (Java `-target-player`).
    #[arg(long = "target-player", value_name = "version")]
    pub(crate) target_player: Option<String>,

    /// SWF version (Java `-swf-version`).
    #[arg(long = "swf-version", value_name = "version")]
    pub(crate) swf_version: Option<String>,

    /// Write the resolved configuration to this file and exit 0.
    #[arg(long = "dump-config", value_name = "filename")]
    pub(crate) dump_config: Option<PathBuf>,

    /// Write a link report to this file (Java `-link-report`).
    /// Structural stub: script/def/dep coverage only, not reference-compatible.
    #[arg(long = "link-report", value_name = "filename")]
    pub(crate) link_report: Option<PathBuf>,

    /// Check only (port-only): full diagnostics, no SWF/link/output
    /// writes (see `docs/workflow/check-mode.md`).
    #[arg(long = "check", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub(crate) check: Option<bool>,

    /// Diagnostics format (Rust-port extension): `text` (default),
    /// `json` (flex-diagnostics/1) or `sarif`; exit codes unchanged.
    #[arg(
        long = "diagnostics-format",
        value_name = "format",
        value_parser = clap::builder::PossibleValuesParser::new(["text", "json", "sarif"])
    )]
    pub(crate) diagnostics_format: Option<String>,
    /// Structured diagnostics file (default stdout; json/sarif only).
    #[arg(long = "diagnostics-output", value_name = "filename")]
    pub(crate) diagnostics_output: Option<PathBuf>,

    /// Generate debuggable SWFs (Java `-compiler.debug`).
    #[arg(long = "debug", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub(crate) debug: Option<bool>,

    /// Enable post-link SWF optimization (Java `-compiler.optimize`).
    #[arg(long = "optimize", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub(crate) optimize: Option<bool>,

    /// AS3 strict error checking (Java `-compiler.strict`).
    #[arg(long = "strict", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub(crate) strict: Option<bool>,

    /// Accessible SWFs (Java `-compiler.accessible`).
    #[arg(long = "accessible", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub(crate) accessible: Option<bool>,

    /// Source-path roots for package-structured lookups (repeatable,
    /// comma-separated like Java `-source-path=foo,bar`; `{locale}` and
    /// `${flexlib}` expand). The target's own directory is always first.
    #[arg(long = "source-path", value_name = "path")]
    pub(crate) source_path: Vec<String>,

    /// Locales for resource-bundle handling (repeatable, comma-separated
    /// like Java `-locale=en_US,ja_JP`); expands `{locale}` in source-path
    /// and library-path entries and loads `locale/<locale>` RB SWCs.
    #[arg(long = "locale", value_name = "locale")]
    pub(crate) locale: Vec<String>,

    /// Theme file(s) to compile with the target (repeatable,
    /// comma-separated; Java `-theme`). `.css` files compile as extra
    /// roots, `.swc` files link statically. Defaults to the config
    /// `<theme>` entries (the SDK ships the Spark theme).
    #[arg(long = "theme", value_name = "filename")]
    pub(crate) theme: Vec<String>,

    /// Extra namespace→manifest mappings (repeatable `uri,manifest`
    /// pairs; Java `-namespace+=uri,manifest`), layered over the config
    /// `<namespaces>` for MXML custom-component resolution.
    #[arg(long = "namespace", value_name = "uri,manifest")]
    pub(crate) namespace: Vec<String>,

    /// Extra SWC → RSL URL bindings (repeatable `swc,rsl-url[,failover]`;
    /// Java `-runtime-shared-library-path`), layered over the config
    /// entries. Statically linked by default (see below).
    #[arg(long = "runtime-shared-library-path", value_name = "swc,rsl-url")]
    pub(crate) runtime_shared_library_path: Vec<String>,

    /// Statically link RSL SWCs (Java
    /// `-static-link-runtime-shared-libraries`, default true). Dynamic
    /// (`false`) linkage is explicitly unsupported: we warn and link
    /// statically.
    #[arg(long = "static-link-runtime-shared-libraries", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub(crate) static_link_rsl: Option<bool>,

    /// Generate network-accessible SWFs (Java `-use-network`, config
    /// `<use-network>`, default true). `false` clears the
    /// `USE_NETWORK_SANDBOX` `FileAttributes` bit.
    #[arg(long = "use-network", value_name = "bool", num_args = 0..=1, require_equals = true, default_missing_value = "true")]
    pub(crate) use_network: Option<bool>,

    /// Default stage size (Java `-default-size <width> <height>`, config
    /// `<default-size>`); `[SWF(width, height)]` metadata wins over both.
    /// Accepts the `=W,H` comma form and the space-separated form.
    #[arg(long = "default-size", value_names = ["width", "height"], num_args = 1..=2)]
    pub(crate) default_size: Option<Vec<String>>,

    /// Default background color (Java `-default-background-color <int>`,
    /// config `<default-background-color>`); `[SWF(backgroundColor)]` and
    /// the MXML root `backgroundColor` win over it. Accepts `0xRRGGBB`,
    /// `#RRGGBB` or decimal.
    #[arg(long = "default-background-color", value_name = "int")]
    pub(crate) default_background_color: Option<String>,

    /// Default script limits (Java `-default-script-limits
    /// <max-recursion-depth> <max-execution-time>`, config
    /// `<default-script-limits>`); `[SWF]` keys win over both. Accepts the
    /// `=depth,time` comma form and the space-separated form.
    #[arg(long = "default-script-limits", value_names = ["max-recursion-depth", "max-execution-time"], num_args = 1..=2)]
    pub(crate) default_script_limits: Option<Vec<String>>,

    /// Default frame rate (Java `-default-frame-rate <int>`, config
    /// `<default-frame-rate>`); `[SWF(frameRate)]` wins over both.
    #[arg(long = "default-frame-rate", value_name = "int")]
    pub(crate) default_frame_rate: Option<String>,

    /// Extra movie frames (Java `-frames.frame [label] [classname] [...]`,
    /// config `<frames><frame>`); repeatable, each value is one
    /// `label,Class1,Class2…` group (commas and/or whitespace separated).
    /// Frames append after the app frame with a stub ABC (per-frame ABC
    /// assignment is still open — see the `movie` module).
    #[arg(long = "frames.frame", value_name = "label,classname...")]
    pub(crate) frames_frame: Vec<String>,

    /// Multi-target spec `<source>[=<output>]` (repeatable; see the
    /// `multi_target` module). Any `--target` enables multi-target
    /// mode; bare file-specs keep single-target behavior.
    #[arg(long = "target", value_name = "source[=output]")]
    pub(crate) target: Vec<String>,

    /// Target file to compile; exactly one, like `Mxmlc.mxmlc()`'s
    /// `OnlyOneSource` rule.
    #[arg(value_name = "file-spec")]
    pub(crate) file_specs: Vec<String>,

    /// Stage 4 explicit ABC-optimizer opt-in (`-optimizer.*`, see
    /// the `optimizer_flags` module). Deliberately separate from
    /// the historic `-optimize` above: only an explicit request
    /// runs the ABC passes.
    #[command(flatten)]
    pub(crate) optimizer: super::optimizer_flags::OptimizerFlags,

    /// Link-swc flags (library paths, externs, RSL lists, frames,
    /// benchmark — see the `swc_flags` module).
    #[command(flatten)]
    pub(crate) swc: super::swc_flags::SwcFlags,
}

impl Args {
    /// Whether any raw `-load-config+=` append was seen (set post-parse).
    pub(crate) fn load_config_append(&self) -> bool {
        self.load_config_append
    }

    /// Effective `--check` mode (`--check=false` is a normal compile).
    pub(crate) fn is_check_mode(&self) -> bool {
        self.check.unwrap_or(false)
    }
}

/// Split repeatable comma-separated multi-value args (`-source-path=foo,bar`
/// plus `-source-path baz`): `None` when the flag was never given (layer
/// falls through to the config), `Some` (possibly empty, as in Java
/// `-locale=`) otherwise.
pub(crate) fn split_multi(values: &[String]) -> Option<Vec<String>> {
    if values.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for value in values {
        for piece in value.split(',') {
            let piece = piece.trim();
            if !piece.is_empty() {
                out.push(piece.to_string());
            }
        }
    }
    Some(out)
}

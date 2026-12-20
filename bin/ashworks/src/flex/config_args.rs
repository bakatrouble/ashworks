//! `ashworks`-only setting definitions: the remainder of
//! the modern surface that the shared `ash_config::defs` groups
//! do not cover, defined once here on `#[derive(FlexConfig)]` and
//! flattened into [`super::args::CommonArgs`] alongside the shared
//! groups. Flags defined in `ash_config::defs` (`flexlib`,
//! `configname`, `target-player`, `output`, `diagnostics-format`)
//! are consumed from there and never re-declared here.
//!
//! These groups stay `ashworks`-local because the corresponding
//! `mxmlc` groups (`Invocation`, `Paths`, `Compiler`,
//! `DiagnosticsExtras`, `OutputExtras` in `mxmlc`) carry
//! spellings and shapes the modern surface deliberately does not
//! expose (dotted `compiler.*` spellings, alias pairs, extra
//! flags); flattening them would silently widen the `ashworks`
//! surface. Each field below keeps the exact spelling, arity and
//! help text the former hand-written `CommonArgs` declared, so
//! parse behavior and translation are unchanged (the equivalence
//! matrix is `tests/unit/gnu_equivalence.rs` + `gnu_errors.rs`).
//! Doc comments here
//! carry no trailing period: clap-derive stripped it from the
//! former hand-written help, while the `FlexConfig` derive emits
//! doc text verbatim — omitting it keeps the rendered remainder
//! help text word-identical to before (modulo line wrapping).

use ash_config_derive::FlexConfig;

/// Invocation flags with no shared definition (`--load-config`,
/// `--project`): the `mxmlc` `Invocation` group also carries
/// `--version`/`--help`/convert triggers, which the clap-driven
/// `ashworks` surface handles itself.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Invocation {
    /// Config file over defaults (repeatable). Naming a config this
    /// way replaces the default `${flexlib}/${configname}-config.xml`,
    /// exactly like `mxmlc --load-config`
    #[flex(compat = "load-config", value_name = "filename")]
    pub load_config: Vec<String>,

    /// Project file (`ashworks.toml`); consumed by the `ashworks` project
    /// layer (`crate::flex::project`): CLI flags beat it, it beats the
    /// `flex-config.xml` layers
    #[flex(compat = "project", value_name = "filename")]
    pub project: Option<String>,

    /// Disable `ashworks.toml` auto-discovery (ashworks layer only; never
    /// forwarded to the pipeline)
    #[flex(compat = "no-project")]
    pub no_project: bool,

    /// AIR mode (the `amxmlc`/`acompc` launcher variants): use
    /// the `air` config unless `--configname` is given explicitly
    #[flex(compat = "air")]
    pub air: bool,
}

/// Path lists (`--source-path`, `--library-path`, and the
///  paths extras `--external-library-path`, `--locale`,
/// `--theme`, `--namespace`): `mxmlc`'s `Paths` group keeps
/// separate dotted/prefix-less fields and rejects
/// `--library-path`/`--external-library-path` alone (pinned
/// pipeline quirks), while the modern surface accepts exactly
/// the prefix-less spellings and translates the two library
/// paths to the pipeline's dotted canonical forms. The dotted
/// spellings themselves are not exposed on the modern surface.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Paths {
    /// Source-path root (repeatable, comma-separated values are
    /// split by the pipeline as for `mxmlc --source-path`)
    #[flex(
        compat = "source-path",
        canonical = "compiler.source-path",
        value_name = "path",
        list
    )]
    pub source_path: Vec<String>,

    /// Extra SWC library path (repeatable). Translated to the
    /// pipeline's `--compiler.library-path`
    #[flex(
        compat = "library-path",
        canonical = "compiler.library-path",
        value_name = "path",
        list
    )]
    pub library_path: Vec<String>,

    /// Extern SWC library path (repeatable, type-check only).
    /// Translated to the pipeline's
    /// `--compiler.external-library-path`
    #[flex(
        compat = "external-library-path",
        canonical = "compiler.external-library-path",
        value_name = "path",
        list
    )]
    pub external_library_path: Vec<String>,

    /// Locale (repeatable, comma-separated values are split by
    /// the pipeline as for `mxmlc --locale`); expands `{locale}`
    /// in paths and loads `locale/<locale>` RB SWCs
    #[flex(
        compat = "locale",
        canonical = "compiler.locale",
        value_name = "locale",
        list
    )]
    pub locale: Vec<String>,

    /// Theme file (repeatable `.css` as extra roots or `.swc`
    /// linked statically, forwarded as `mxmlc --theme`); defaults
    /// to the config `<theme>` entries
    #[flex(
        compat = "theme",
        canonical = "compiler.theme",
        value_name = "filename",
        list
    )]
    pub theme: Vec<String>,

    /// Extra namespace-to-manifest mapping (repeatable
    /// `uri,manifest`), layered over the config `<namespaces>`
    #[flex(
        compat = "namespace",
        canonical = "compiler.namespaces.namespace",
        value_name = "uri,manifest",
        list
    )]
    pub namespace: Vec<String>,
}

/// SWC/RSL class-and-binding lists (second widening):
/// `--externs`, `--includes`, `--include-libraries`,
/// `--include-resource-bundles`, `--runtime-shared-library-path`,
/// `--runtime-shared-libraries` and `--rsl-domain` — the
/// `Vec<String>` fields of `mxmlc`'s `SwcRsl` group
/// (`flex-compiler`'s `mxmlc::cli::config_args::swc_rsl`) whose
/// shapes are
/// homogeneous one-value repeatables. `mxmlc`'s `SwcRsl`
/// remainder (the tri-state toggles, the scalar
/// `resource-bundle-list`) is exposed by
/// [`SwcRslRemainder`] below; `frames.frame` stays unexposed
/// (a dotted-only spelling with no prefix-less form).
/// `include-libraries` is `mxmlc`'s single field with compat
/// `compiler.include-libraries` + GNU alias `include-libraries`;
/// the modern surface exposes only the alias spelling and
/// translates to the compat (dotted) form, exactly like
/// `--library-path`. Every other field forwards prefix-less.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct SwcLists {
    /// Extern class list (repeatable, comma-separated)
    #[flex(compat = "externs", value_name = "classname")]
    pub externs: Vec<String>,

    /// Forced-include class list (repeatable, comma-separated)
    #[flex(compat = "includes", value_name = "classname", list)]
    pub includes: Vec<String>,

    /// SWC to force-load at link (repeatable). Translated to
    /// the pipeline's `--compiler.include-libraries`
    #[flex(
        compat = "include-libraries",
        canonical = "compiler.include-libraries",
        value_name = "library"
    )]
    pub include_libraries: Vec<String>,

    /// Resource bundle to include (repeatable, comma-separated)
    #[flex(compat = "include-resource-bundles", value_name = "bundle", list)]
    pub include_resource_bundles: Vec<String>,

    /// Extra SWC-to-RSL URL binding (repeatable
    /// `swc,rsl-url[,failover]`)
    #[flex(
        compat = "runtime-shared-library-path",
        value_name = "swc,rsl-url",
        list
    )]
    pub runtime_shared_library_path: Vec<String>,

    /// Runtime-shared-library URL without an associated SWC
    /// (repeatable, comma-separated)
    #[flex(compat = "runtime-shared-libraries", value_name = "rsl-url,...")]
    pub runtime_shared_libraries: Vec<String>,

    /// RSL application domain (`swc,domain`, repeatable);
    /// accepted and recorded (a no-op under the static-link
    /// default)
    #[flex(
        compat = "rsl-domain",
        canonical = "runtime-shared-library-settings.application-domain",
        value_name = "swc,domain"
    )]
    pub rsl_domain: Vec<String>,
}

/// SWC/RSL remainder (fourth widening): the tri-state
/// toggles `static-link-runtime-shared-libraries`,
/// `include-inheritance-dependencies-only` and `benchmark`
/// plus the scalar `resource-bundle-list` — the remaining
/// fields of `mxmlc`'s `SwcRsl` group
/// (`flex-compiler`'s `mxmlc::cli::config_args::swc_rsl`)
/// beside the
/// lists in [`SwcLists`], mirrored with the same spellings
/// and shapes (the `use-network` toggle pattern for the
/// bools, the `link-report` String precedent for the
/// scalar). `frames.frame` stays unexposed: its name is
/// dotted-only, so there is no prefix-less spelling to put
/// on the modern surface (the `optimizer.*` precedent).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct SwcRslRemainder {
    /// Statically link runtime-shared libraries
    /// (`--static-link-runtime-shared-libraries[=true|false]`,
    /// default true)
    #[flex(compat = "static-link-runtime-shared-libraries", value_name = "bool")]
    pub static_link_runtime_shared_libraries: Option<bool>,

    /// Only pull inheritance dependencies
    /// (`--include-inheritance-dependencies-only[=true|false]`,
    /// default false)
    #[flex(compat = "include-inheritance-dependencies-only", value_name = "bool")]
    pub include_inheritance_dependencies_only: Option<bool>,

    /// Print benchmark timings
    /// (`--benchmark[=true|false]`, default false)
    #[flex(compat = "benchmark", value_name = "bool")]
    pub benchmark: Option<bool>,

    /// Write the resource-bundle list to this file
    /// (written by a successful build only; `check` writes
    /// nothing)
    #[flex(compat = "resource-bundle-list", value_name = "filename")]
    pub resource_bundle_list: Option<String>,
}

/// Movie defaults (third widening): `--use-network`,
/// `--default-size`, `--default-background-color`,
/// `--default-script-limits` and `--default-frame-rate` — the
/// complete `mxmlc` `MovieDefaults` group
/// (`flex-compiler`'s `mxmlc::cli::config_args::defaults`),
/// mirrored on
/// the derive with the same spellings and arities. The pair
/// fields are `Option<Vec<String>>` (`num_args = "1..=2"`, so
/// the space and comma forms parse identically as in `mxmlc`);
/// translation comma-joins them into the canonical `=` form —
/// the pipeline flattens comma/space pieces and requires
/// exactly two, so every probed edge (greedy space-form token
/// eating, duplicate append, 3-piece and empty values, the
/// per-flag validation diagnostics) forwards byte-identically
/// (evidence in `tests/unit/defaults_equivalence.rs`).
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct MovieDefaults {
    /// Generate network-accessible SWFs
    /// (`--use-network[=true|false]`, default true); `false`
    /// clears the `USE_NETWORK_SANDBOX` bit
    #[flex(compat = "use-network", value_name = "bool")]
    pub use_network: Option<bool>,

    /// Default stage size (`<width> <height>`, space or comma
    /// form); `[SWF(width, height)]` metadata wins over both
    #[flex(compat = "default-size", value_names = ["width", "height"], num_args = "1..=2")]
    pub default_size: Option<Vec<String>>,

    /// Default background color (`0xRRGGBB`, `#RRGGBB` or
    /// decimal int)
    #[flex(compat = "default-background-color", value_name = "int")]
    pub default_background_color: Option<String>,

    /// Default script limits (`<max-recursion-depth>
    /// <max-execution-time>`, space or comma form)
    #[flex(
        compat = "default-script-limits",
        value_names = ["max-recursion-depth", "max-execution-time"],
        num_args = "1..=2"
    )]
    pub default_script_limits: Option<Vec<String>>,

    /// Default frame rate (positive int)
    #[flex(compat = "default-frame-rate", value_name = "int")]
    pub default_frame_rate: Option<String>,
}

/// Output scalars (third widening): `--swf-version` and
/// `--link-report`, the scalar fields of `mxmlc`'s
/// `OutputExtras` group
/// (`flex-compiler`'s `mxmlc::cli::config_args::output`) not
/// already
/// carried by the `ashworks` subcommands (`dump-config` is the
/// dump-config subcommand's `-o`; `target` is `--target`).
/// `link-report` is `Option<String>` here (not the pipeline's
/// `Option<PathBuf>`), following the `diagnostics-output`
/// precedent: an empty `--link-report=` forwards verbatim to
/// the pipeline's own rejection.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct OutputScalars {
    /// SWF version (e.g. `27`)
    #[flex(compat = "swf-version", value_name = "version")]
    pub swf_version: Option<String>,

    /// Write a link report to this file
    #[flex(compat = "link-report", value_name = "filename")]
    pub link_report: Option<String>,
}

/// Tri-state bool toggles (`--debug`/`--optimize`/`--strict`):
/// bare flag means `true`, the value needs `=` (the derive's
/// optional-value bool pattern, identical to the former
/// hand-written clap attributes). The dotted `compiler.*`
/// spellings are not exposed on the modern surface.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Toggles {
    /// Generate debuggable SWFs (`--debug[=true|false]`)
    #[flex(compat = "debug", canonical = "compiler.debug", value_name = "bool")]
    pub debug: Option<bool>,

    /// Enable post-link SWF optimization (`--optimize[=true|false]`)
    #[flex(
        compat = "optimize",
        canonical = "compiler.optimize",
        value_name = "bool"
    )]
    pub optimize: Option<bool>,

    /// AS3 strict error checking (`--strict[=true|false]`)
    #[flex(compat = "strict", canonical = "compiler.strict", value_name = "bool")]
    pub strict: Option<bool>,
}

/// Remainder shared by `build`/`check`/`dump-config`:
/// `--diagnostics-output` and the multi-target `--target` spec.
/// `diagnostics-output` is `Option<String>` here (not the
/// pipeline's `Option<PathBuf>`) so an empty `--diagnostics-output=`
/// is accepted at this layer and forwarded verbatim, exactly as
/// the former hand-written field behaved; the pipeline's own
/// parser then rejects it with the pipeline diagnostic.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Remainder {
    /// Structured diagnostics file (default stdout; json/sarif only)
    #[flex(compat = "diagnostics-output", value_name = "filename")]
    pub diagnostics_output: Option<String>,

    /// Multi-target spec `<source>[=<output>]` (repeatable), passed
    /// through to the pipeline's multi-target mode. Do not combine
    /// with positional targets; the pipeline rejects that mix
    #[flex(compat = "target", value_name = "source[=output]")]
    pub target: Vec<String>,

    /// Emit structured diagnostics as JSON (shorthand for
    /// `--diagnostics-format=json`; an explicit format wins)
    #[flex(compat = "json")]
    pub json: bool,

    /// Error cap (`--max-errors=<n>`): absent keeps the reference
    /// cap (compilation stops after 100 errors); `0` lifts it so
    /// every error surfaces individually
    #[flex(compat = "max-errors", value_name = "n")]
    pub max_errors: Option<String>,
}

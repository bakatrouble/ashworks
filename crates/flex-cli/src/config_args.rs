//! `flex`-only setting definitions (FLEX-160): the remainder of
//! the modern surface that the shared `flex_config::defs` groups
//! do not cover, defined once here on `#[derive(FlexConfig)]` and
//! flattened into [`super::args::CommonArgs`] alongside the shared
//! groups. Flags defined in `flex_config::defs` (`flexlib`,
//! `configname`, `target-player`, `output`, `diagnostics-format`)
//! are consumed from there and never re-declared here.
//!
//! These groups stay `flex`-local because the corresponding
//! `mxmlc` groups (`Invocation`, `Paths`, `Compiler`,
//! `DiagnosticsExtras`, `OutputExtras` in `mxmlc-cli`) carry
//! spellings and shapes the modern surface deliberately does not
//! expose (dotted `compiler.*` spellings, alias pairs, extra
//! flags); flattening them would silently widen the `flex`
//! surface. Each field below keeps the exact spelling, arity and
//! help text the former hand-written `CommonArgs` declared, so
//! parse behavior and translation are unchanged (the equivalence
//! matrix is `tests/unit/gnu_equivalence.rs` + `gnu_errors.rs`).
//! Doc comments here
//! carry no trailing period: clap-derive stripped it from the
//! former hand-written help, while the `FlexConfig` derive emits
//! doc text verbatim — omitting it keeps the rendered remainder
//! help text word-identical to before (modulo line wrapping).

use flex_config_derive::FlexConfig;

/// Invocation flags with no shared definition (`--load-config`,
/// `--project`): the `mxmlc` `Invocation` group also carries
/// `--version`/`--help`/convert triggers, which the clap-driven
/// `flex` surface handles itself.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct Invocation {
    /// Config file over defaults (repeatable). Naming a config this
    /// way replaces the default `${flexlib}/${configname}-config.xml`,
    /// exactly like `mxmlc --load-config`
    #[flex(compat = "load-config", value_name = "filename")]
    pub load_config: Vec<String>,

    /// Project file (`flex.toml`); delegated to `mxmlc --project`, so
    /// project discovery and precedence are the pipeline's own
    #[flex(compat = "project", value_name = "filename")]
    pub project: Option<String>,
}

/// Path lists (`--source-path`, `--library-path`, and the
/// FLEX-2 paths extras `--external-library-path`, `--locale`,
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
}

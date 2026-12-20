//! Compiler-flag group (widening): the remaining
//! prefix-less spellings of `mxmlc`'s `Compiler` group
//! (`flex-compiler`'s `mxmlc::cli::config_args::compiler`) that
//! the modern
//! surface did not yet expose — the tri-state toggles
//! `accessible`, `as3`, `es`, `warnings`,
//! `keep-generated-actionscript`, the three `show-*-warnings`
//! switches, `omit-trace-statements` and
//! `allow-source-path-overlap`, plus the repeatable `--define`
//! list and the port-only driver knobs `--jobs` and
//! `--incremental-cache-dir`. Each field mirrors the pipeline
//! field's spelling and shape (`compat` = the pipeline's
//! canonical dotted name where the pipeline defines one, so
//! translation emits that exact form; `allow-source-path-overlap`
//! is dotted-only in `mxmlc`, so the modern surface accepts the
//! leaf spelling and translates to the dotted canonical, the
//! `--library-path` precedent). The dotted spellings themselves
//! stay unexposed on `ashworks` (exit 2 at this layer).
//!
//! Doc comments carry no trailing period (the `config_args`
//! precedent: the derive emits doc text verbatim, and omitting
//! the period kept the former hand-written help identical).

use flex_config_derive::FlexConfig;

/// Compiler toggles, defines and driver knobs shared by
/// `build`/`check`/`dump-config`.
#[derive(Debug, Default, Clone, PartialEq, Eq, FlexConfig)]
pub struct CompilerFlags {
    /// Accessible SWFs (`--accessible[=true|false]`, Java
    /// `-compiler.accessible`)
    #[flex(
        compat = "accessible",
        canonical = "compiler.accessible",
        value_name = "bool"
    )]
    pub accessible: Option<bool>,

    /// AS3 object model (`--as3[=true|false]`, Java `-compiler.as3`)
    #[flex(compat = "as3", canonical = "compiler.as3", value_name = "bool")]
    pub as3: Option<bool>,

    /// ES object model (`--es[=true|false]`, Java `-compiler.es`)
    #[flex(compat = "es", canonical = "compiler.es", value_name = "bool")]
    pub es: Option<bool>,

    /// Warnings toggle (`--warnings[=true|false]`)
    #[flex(compat = "warnings", value_name = "bool")]
    pub warnings: Option<bool>,

    /// Keep generated ActionScript
    /// (`--keep-generated-actionscript[=true|false]`, Java
    /// `-compiler.keep-generated-actionscript`)
    #[flex(
        compat = "keep-generated-actionscript",
        canonical = "compiler.keep-generated-actionscript",
        value_name = "bool"
    )]
    pub keep_generated_actionscript: Option<bool>,

    /// ASC lint warnings (`--show-actionscript-warnings[=true|false]`,
    /// Java `-compiler.show-actionscript-warnings`)
    #[flex(
        compat = "show-actionscript-warnings",
        canonical = "compiler.show-actionscript-warnings",
        value_name = "bool"
    )]
    pub show_actionscript_warnings: Option<bool>,

    /// Binding-extension warnings
    /// (`--show-binding-warnings[=true|false]`, Java
    /// `-compiler.show-binding-warnings`)
    #[flex(
        compat = "show-binding-warnings",
        canonical = "compiler.show-binding-warnings",
        value_name = "bool"
    )]
    pub show_binding_warnings: Option<bool>,

    /// Deprecated-API warnings
    /// (`--show-deprecation-warnings[=true|false]`, Java
    /// `-compiler.show-deprecation-warnings`)
    #[flex(
        compat = "show-deprecation-warnings",
        canonical = "compiler.show-deprecation-warnings",
        value_name = "bool"
    )]
    pub show_deprecation_warnings: Option<bool>,

    /// Omit trace statements (`--omit-trace-statements[=true|false]`,
    /// Java `-compiler.omit-trace-statements`, default true)
    #[flex(
        compat = "omit-trace-statements",
        canonical = "compiler.omit-trace-statements",
        value_name = "bool"
    )]
    pub omit_trace_statements: Option<bool>,

    /// Allow overlapping source-path entries
    /// (`--allow-source-path-overlap[=true|false]`; translated to
    /// the pipeline's dotted `-compiler.allow-source-path-overlap`)
    #[flex(
        compat = "allow-source-path-overlap",
        canonical = "compiler.allow-source-path-overlap",
        value_name = "bool"
    )]
    pub allow_source_path_overlap: Option<bool>,

    /// Define (`NAMESPACE::name,value`, repeatable; translated to
    /// the pipeline's `--compiler.define`, Java `-compiler.define`)
    #[flex(
        compat = "define",
        canonical = "compiler.define",
        value_name = "name,value"
    )]
    pub define: Vec<String>,

    /// Extra AS3 metadata to keep (repeatable; translated to the
    /// pipeline's `--compiler.keep-as3-metadata`, Java
    /// `-compiler.keep-as3-metadata`)
    #[flex(
        compat = "keep-as3-metadata",
        canonical = "compiler.keep-as3-metadata",
        value_name = "name"
    )]
    pub keep_as3_metadata: Vec<String>,

    /// Parallel worker count (`-j`/`--jobs[=<n>]`, port-only;
    /// absent = 1, bare = available parallelism, the `auto`
    /// sentinel — same shape as the pipeline's `-jobs`)
    #[flex(
        compat = "jobs",
        short = 'j',
        value_name = "n",
        num_args = "0..=1",
        default_missing = "auto"
    )]
    pub jobs: Option<String>,

    /// Persistent per-unit cache directory (port-only
    /// `--incremental-cache-dir`; absent disables the cache)
    #[flex(compat = "incremental-cache-dir", value_name = "dir")]
    pub incremental_cache_dir: Option<String>,

    /// Generate frame loader (`--generate-frame-loader[=true|false]`,
    /// Java `-generate-frame-loader`)
    #[flex(compat = "generate-frame-loader", value_name = "bool")]
    pub generate_frame_loader: Option<bool>,

    /// Tools locale (`--tools-locale <locale>`, Java
    /// `-tools-locale`; availability is the pipeline's check)
    #[flex(compat = "tools-locale", value_name = "locale")]
    pub tools_locale: Option<String>,

    /// Projector stub file (`--projector <file>`, Java
    /// `-projector`; an unreadable stub falls back to the plain
    /// SWF in the pipeline)
    #[flex(compat = "projector", value_name = "file")]
    pub projector: Option<String>,

    /// Raw metadata XML (`--raw-metadata <xml>`, Java
    /// `-raw-metadata`)
    #[flex(compat = "raw-metadata", value_name = "xml")]
    pub raw_metadata: Option<String>,
}
